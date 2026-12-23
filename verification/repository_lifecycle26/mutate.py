"""Compile targeted mutations on the exact local product in an isolated lean core-only target."""
import argparse,hashlib,io,json,os,subprocess,tarfile,tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
TEST='crates/core/tests/navigation_contract.rs'
MUTATIONS={
 'accept_forbidden_published_marker':('crates/core/src/store.rs','!s.revision.starts_with(crate::repository::UNINDEXED_PREFIX)','true','explicit_repository_lifecycle_preserves_old_readers_and_scope'),
 'accept_other_revision_receipt':('crates/core/src/repository.rs','revision == state.revision,','true,','scan_receipts_are_revision_bound_atomic_and_validate_physical_schema'),
}
def digest(b):return hashlib.sha256(b).hexdigest()
def run(ref):
 head=subprocess.check_output(['git','rev-parse',ref+'^{commit}'],cwd=ROOT,text=True).strip()
 pack=subprocess.check_output(['git','archive',head,'Cargo.toml','Cargo.lock','crates'],cwd=ROOT)
 modules={m:subprocess.check_output(['git','show',head+':'+m],cwd=ROOT).decode()for m,*_ in MUTATIONS.values()}
 if any(modules[m].count(old)!=1 for m,old,_,_ in MUTATIONS.values()):raise ValueError('mutation anchor changed')
 with tempfile.TemporaryDirectory(prefix='p26-store-mutation-') as tmp:
    tmp=Path(tmp)
    with tarfile.open(fileobj=io.BytesIO(pack)) as t:t.extractall(tmp,filter='data')
    env=dict(os.environ,CARGO_TARGET_DIR=str(tmp/'build'),CARGO_BUILD_JOBS='2',CARGO_PROFILE_DEV_DEBUG='0',CARGO_PROFILE_TEST_DEBUG='0',CARGO_INCREMENTAL='0')
    results=[]
    for name,(m,old,value,case) in [(f'baseline_{key}',(m,old,old,case))for key,(m,old,_,case)in MUTATIONS.items()]+list(MUTATIONS.items()):
        for mod,source in modules.items():(tmp/mod).write_text(source)
        (tmp/m).write_text(modules[m].replace(old,value))
        p=subprocess.run(['cargo','test','--offline','--locked','-p','cg-core','--test','navigation_contract',case,'--','--exact'],cwd=tmp,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=240)
        baseline=name.startswith('baseline_')
        if p.returncode!=(0 if baseline else 101) or ('test '+case+' ... '+('ok' if baseline else 'FAILED')) not in p.stdout or ('1 passed; 0 failed' if baseline else '0 passed; 1 failed')not in p.stdout:raise RuntimeError(name+': '+p.stdout[-1800:])
        results.append({'name':name,'status':'passed' if baseline else 'killed','test':case,'rc':p.returncode})
    return dict(commit=head,source_sha256={m:digest(s.encode())for m,s in modules.items()},test_sha256=digest((tmp/TEST).read_bytes()),mutator_sha256=digest(Path(__file__).read_bytes()),lock_sha256=digest((tmp/'Cargo.lock').read_bytes()),compiler=subprocess.check_output(['rustc','--version'],text=True).strip(),results=results)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--ref',required=True);p.add_argument('--out',required=True,type=Path)
 opt=p.parse_args();d=run(opt.ref);opt.out.write_text(json.dumps(d,indent=2)+'\n');print(json.dumps(d['results']))
