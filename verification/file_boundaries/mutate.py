"""Small offline mutation of first-party range logic; compiles the complete Rust core and real test."""
import argparse,hashlib,io,json,os,subprocess,tarfile,tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
MODULE='crates/core/src/node_batch.rs'
TEST='crates/core/tests/damaged_archives.rs'
CASE='opaque_optional_annotations_do_not_override_authoritative_identity_or_poison_other_rows'
OLD='node.start_line > 0 && node.start_line <= node.end_line'
MUTATIONS={'reject_first_source_line':'node.start_line > 1 && node.start_line <= node.end_line',
           'accept_zero_line':'node.start_line <= node.end_line'}
def digest(b):return hashlib.sha256(b).hexdigest()
def run(ref):
    head=subprocess.check_output(['git','rev-parse',ref+'^{commit}'],cwd=ROOT,text=True).strip()
    # Only first-party local Git member source and manifest. Default core does
    # not compile the optional syntax kernel. No target sharing or remote I/O.
    pack=subprocess.check_output(['git','archive',head,'Cargo.toml','Cargo.lock','crates'],cwd=ROOT)
    baseline=subprocess.check_output(['git','show',head+':'+MODULE],cwd=ROOT).decode()
    if baseline.count(OLD)!=1:raise ValueError('mutation anchor changed')
    with tempfile.TemporaryDirectory(prefix='p23-core-mutation-') as tmp:
        tmp=Path(tmp)
        with tarfile.open(fileobj=io.BytesIO(pack)) as t:t.extractall(tmp,filter='data')
        env=dict(os.environ,CARGO_TARGET_DIR=str(tmp/'build'),CARGO_BUILD_JOBS='2',CARGO_PROFILE_DEV_DEBUG='0',CARGO_PROFILE_TEST_DEBUG='0',CARGO_INCREMENTAL='0')
        results=[]
        for name,value in [('baseline',OLD),*MUTATIONS.items()]:
            (tmp/MODULE).write_text(baseline.replace(OLD,value))
            p=subprocess.run(['cargo','test','--offline','--locked','-p','cg-core','--test','damaged_archives',CASE,'--','--exact'],
                cwd=tmp,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=240)
            passed=name=='baseline'
            if p.returncode!=(0 if passed else 101) or ('test '+CASE+' ... '+('ok' if passed else 'FAILED')) not in p.stdout or ('1 passed; 0 failed' if passed else '0 passed; 1 failed')not in p.stdout:
                raise RuntimeError(name+': '+p.stdout[-1100:])
            results.append({'name':name,'status':'passed' if passed else 'killed','test':CASE,'rc':p.returncode})
        return dict(commit=head,source_sha256=digest(baseline.encode()),test_sha256=digest((tmp/TEST).read_bytes()),
                    mutator_sha256=digest(Path(__file__).read_bytes()),lock_sha256=digest((tmp/'Cargo.lock').read_bytes()),
                    compiler=subprocess.check_output(['rustc','--version'],text=True).strip(),results=results)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--ref',required=True);p.add_argument('--out',required=True,type=Path)
    opt=p.parse_args();d=run(opt.ref);opt.out.write_text(json.dumps(d,indent=2)+'\n');print(json.dumps(d['results']))
