"""Four independently compiled explore-call faults; no change to the live checkout."""
import argparse,hashlib,io,json,os,subprocess,tarfile,tempfile
from pathlib import Path
FAULTS=[
 ('assume-all-archives-qualified','qualifier != "NULL" && edge_semantics::has_published_qualifiers(db, repo)?','qualifier != "NULL"','opening_writer_and_republishing_other_repo_never_certifies_old_heuristics'),
 ('traverse-a-fourth-hop','if witness.len() < HOPS','if witness.len() <= HOPS','exact_call_chains_exclude_virtual_noncall_missing_locations_cycles_and_other_projects'),
 ('promote-noncall-reference',"e.kind='calls' ORDER BY e.rowid","e.kind IN ('calls','references') ORDER BY e.rowid",'exact_call_chains_exclude_virtual_noncall_missing_locations_cycles_and_other_projects'),
 ('read-thirteenth-caller','const PER_NODE: usize = 12;','const PER_NODE: usize = 13;','busy_root_partial_evidence_is_never_an_exhaustive_negative')]
def run(root,rev):
    rev=subprocess.check_output(['git','-C',root,'rev-parse',rev+'^{commit}'],text=True).strip()
    src=subprocess.check_output(['git','-C',root,'archive',rev,'Cargo.toml','Cargo.lock','crates'])
    out=[]
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w);repo=tmp/'repo';repo.mkdir()
        with tarfile.open(fileobj=io.BytesIO(src),mode='r:') as t:t.extractall(repo,filter='data')
        env=dict(os.environ,CARGO_TARGET_DIR=str(tmp/'build'),CARGO_BUILD_JOBS='2',CARGO_PROFILE_DEV_DEBUG='0',CARGO_PROFILE_TEST_DEBUG='0',CARGO_INCREMENTAL='0')
        def test(*args):
            return subprocess.run(['cargo','test','--offline','--locked','-p','cg-core','--test','explore_budget',*args],cwd=repo,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=420)
        control=test()
        if control.returncode or '8 passed' not in control.stdout:raise RuntimeError('unmodified baseline not green: '+control.stdout[-1200:])
        p=repo/'crates/core/src/explore_calls.rs';good=p.read_text()
        for label,old,new,name in FAULTS:
            if good.count(old)!=1:raise ValueError('mutation site changed: '+label)
            p.write_text(good.replace(old,new))
            full='caller_sites::'+name
            result=test(full,'--','--exact')
            if result.returncode==0 and '1 passed' in result.stdout:state='survived'
            elif result.returncode and f'test {full} ... FAILED' in result.stdout and 'panicked at' in result.stdout and '0 passed; 1 failed' in result.stdout:state='killed'
            else:raise RuntimeError('invalid mutation '+label+': '+result.stdout[-1200:])
            out.append(dict(fault=label,failing_test=full if state=='killed' else None,outcome=state));print(label,state,flush=True)
    return dict(revision=rev,runner_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),baseline='8 passed',cases=out)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('repository',type=Path);p.add_argument('revision');p.add_argument('out',type=Path)
    a=p.parse_args();d=run(a.repository.resolve(),a.revision);a.out.write_text(json.dumps(d,indent=2)+'\n')
    if not all(c['outcome']=='killed' for c in d['cases']):raise SystemExit(1)
