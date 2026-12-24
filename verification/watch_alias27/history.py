"""Run an unchanged, non-upstream, historical watcher regression on actual binaries."""
import argparse,hashlib,json,os,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
SCRIPT=HERE.parent/'watch_storage/control.py'
OLD_SOURCE='a06ccfa'
def digest(path):
    with path.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def measure(old,candidate=None):
    assert SCRIPT.read_bytes()==subprocess.check_output(['git','-C',HERE.parent.parent,'show',OLD_SOURCE+':verification/watch_storage/control.py'])
    sha=digest(SCRIPT)
    hashes={str(p):digest(p) for p in (old,candidate) if p is not None}
    def lane(binary,should_pass):
        with tempfile.TemporaryDirectory(prefix='watch-alias-history27-') as tmp:
            out=Path(tmp)/'result.json'
            env=dict(os.environ)
            if not should_pass:env['LLVM_PROFILE_FILE']=os.devnull
            p=subprocess.run(['python3',SCRIPT,'--cli',binary,'--out',out],env=env,capture_output=True,text=True,timeout=45)
            result={'binary_sha256':hashes[str(binary)],'returncode':p.returncode}
            if should_pass:
                assert p.returncode==0,(p.returncode,p.stderr)
                data=json.loads(out.read_bytes());assert data['binary_sha256']==hashes[str(binary)]
                assert data['out_of_tree_write_visible_on_disk_but_not_in_index'] is True
                assert data['in_tree_notification_published_real_source'] is True
                assert data['directed_caller_paths']==['entry.ts'] and data['noncalling_decoy_excluded']=='decoy.ts'
                result['observed']=data
            else:
                assert p.returncode!=0 and not out.exists(),p.stdout
                assert 'control.py", line 51' in p.stderr and 'RuntimeError: deadline waiting for <lambda>' in p.stderr,p.stderr
                result['observed_failure']='historical line51 deadline waiting for <lambda>'
                result['stderr']=p.stderr.replace(str(HERE.parent.parent),'<checkout>')
            return result
    old_result=lane(old,False);current=lane(candidate,True) if candidate is not None else None
    assert digest(SCRIPT)==sha and all(digest(Path(p))==h for p,h in hashes.items())
    return {'historical_source':OLD_SOURCE,'historical_script_sha256':sha,'driver_sha256':digest(Path(__file__)),
            'original_case_credit':False,'old':old_result,'candidate':current}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--old',required=True,type=Path);p.add_argument('--candidate',type=Path);p.add_argument('--out',required=True,type=Path)
    a=p.parse_args();d=measure(a.old.resolve(),a.candidate.resolve() if a.candidate else None);a.out.write_text(json.dumps(d,indent=2)+'\n');print(json.dumps(d))
