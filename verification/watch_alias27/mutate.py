"""Compile two targeted alias-admission mutants on the exact local source commit."""
import argparse,hashlib,io,json,os,subprocess,tarfile,tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
MODULE='crates/indexer/src/selective/policy.rs'
MUTATIONS={
 'ignore_multiply_linked_source':('if m.st_nlink != 1 {','if false {','sampled_metadata_distinguishes_alias_missing_unsafe_and_replaced_root'),
 'alias_masks_later_unsafe_leaf':('needs_full.get_or_insert("aliased previously indexed watcher source");','return Err(super::super::FullScopeRequired("aliased previously indexed watcher source").into());','aliased_or_absent_name_never_masks_an_unsafe_leaf_in_either_order')
}
def digest(b):return hashlib.sha256(b).hexdigest()
def run(ref):
 head=subprocess.check_output(['git','rev-parse',ref+'^{commit}'],cwd=ROOT,text=True).strip()
 pack=subprocess.check_output(['git','archive',head,'Cargo.toml','Cargo.lock','crates'],cwd=ROOT)
 baseline=subprocess.check_output(['git','show',head+':'+MODULE],cwd=ROOT).decode()
 assert all(baseline.count(old)==1 for old,_,_ in MUTATIONS.values())
 with tempfile.TemporaryDirectory(prefix='watch-alias-mutation27-') as tmp:
    tmp=Path(tmp)
    with tarfile.open(fileobj=io.BytesIO(pack)) as t:t.extractall(tmp,filter='data')
    env=dict(os.environ,CARGO_TARGET_DIR=str(tmp/'build'),CARGO_BUILD_JOBS='2',CARGO_PROFILE_DEV_DEBUG='0',CARGO_PROFILE_TEST_DEBUG='0',CARGO_INCREMENTAL='0')
    results=[]
    for name,(old,value,leaf) in [(f'baseline_{key}',(old,old,leaf))for key,(old,_,leaf)in MUTATIONS.items()]+list(MUTATIONS.items()):
        (tmp/MODULE).write_text(baseline.replace(old,value))
        case='selective::policy::watch_tests::'+leaf
        p=subprocess.run(['cargo','test','--offline','--locked','-p','cg-indexer','--lib',case,'--','--exact'],cwd=tmp,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=420)
        positive=name.startswith('baseline_')
        if p.returncode!=(0 if positive else 101) or ('test '+case+' ... '+('ok' if positive else 'FAILED')) not in p.stdout or ('1 passed; 0 failed' if positive else '0 passed; 1 failed')not in p.stdout:raise RuntimeError(name+': '+p.stdout[-2200:])
        results.append({'name':name,'status':'passed' if positive else 'killed','test':case,'rc':p.returncode})
    return dict(commit=head,source_sha256=digest(baseline.encode()),mutator_sha256=digest(Path(__file__).read_bytes()),lock_sha256=digest((tmp/'Cargo.lock').read_bytes()),compiler=subprocess.check_output(['rustc','--version'],text=True).strip(),results=results)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--ref',required=True);p.add_argument('--out',required=True,type=Path)
 opt=p.parse_args();d=run(opt.ref);opt.out.write_text(json.dumps(d,indent=2)+'\n');print(json.dumps(d['results']))
