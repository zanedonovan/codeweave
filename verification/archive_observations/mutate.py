"""Offline tests of source-evidence and repo-isolation guards; compiles the complete Rust core and real test."""
import argparse,hashlib,io,json,os,subprocess,tarfile,tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
MODULE='crates/core/src/archive_observation.rs'
TEST='crates/core/tests/navigation_contract.rs'
MUTATIONS={
 'omit_repo_boundary':('FROM node WHERE repo=? AND kind=? ORDER BY id LIMIT ?', 'FROM node WHERE ? IS NOT NULL AND kind=? ORDER BY id LIMIT ?', 'kind_scan_keeps_one_wal_view_and_rejects_partial_results'),
 'accept_mismatched_retained_source':('format!("{:x}", Sha256::digest(text.as_bytes())) == hash', '!text.is_empty() || format!("{:x}", Sha256::digest(text.as_bytes())) == hash','retained_observation_checks_identity_before_source_and_scope'),
}
def digest(b):return hashlib.sha256(b).hexdigest()
def run(ref):
    head=subprocess.check_output(['git','rev-parse',ref+'^{commit}'],cwd=ROOT,text=True).strip()
    # Only first-party local Git member source and manifest. Default core does
    # not compile the optional syntax kernel. No target sharing or remote I/O.
    pack=subprocess.check_output(['git','archive',head,'Cargo.toml','Cargo.lock','crates'],cwd=ROOT)
    baseline=subprocess.check_output(['git','show',head+':'+MODULE],cwd=ROOT).decode()
    if any(baseline.count(old)!=1 for old,_,_ in MUTATIONS.values()):raise ValueError('mutation anchor changed')
    with tempfile.TemporaryDirectory(prefix='p24-source-kind-mutation-') as tmp:
        tmp=Path(tmp)
        with tarfile.open(fileobj=io.BytesIO(pack)) as t:t.extractall(tmp,filter='data')
        env=dict(os.environ,CARGO_TARGET_DIR=str(tmp/'build'),CARGO_BUILD_JOBS='2',CARGO_PROFILE_DEV_DEBUG='0',CARGO_PROFILE_TEST_DEBUG='0',CARGO_INCREMENTAL='0')
        results=[]
        for name,(old,value,case) in [(f'baseline_{key}',(old,old,case))for key,(old,_,case)in MUTATIONS.items()]+list(MUTATIONS.items()):
            (tmp/MODULE).write_text(baseline.replace(old,value))
            p=subprocess.run(['cargo','test','--offline','--locked','-p','cg-core','--test','navigation_contract',case,'--','--exact'],
                cwd=tmp,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=240)
            passed=name.startswith('baseline_')
            if p.returncode!=(0 if passed else 101) or ('test '+case+' ... '+('ok' if passed else 'FAILED')) not in p.stdout or ('1 passed; 0 failed' if passed else '0 passed; 1 failed')not in p.stdout:
                raise RuntimeError(name+': '+p.stdout[-1100:])
            results.append({'name':name,'status':'passed' if passed else 'killed','test':case,'rc':p.returncode})
        return dict(commit=head,source_sha256=digest(baseline.encode()),test_sha256=digest((tmp/TEST).read_bytes()),
                    mutator_sha256=digest(Path(__file__).read_bytes()),lock_sha256=digest((tmp/'Cargo.lock').read_bytes()),
                    compiler=subprocess.check_output(['rustc','--version'],text=True).strip(),results=results)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--ref',required=True);p.add_argument('--out',required=True,type=Path)
    opt=p.parse_args();d=run(opt.ref);opt.out.write_text(json.dumps(d,indent=2)+'\n');print(json.dumps(d['results']))
