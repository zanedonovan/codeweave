"""Three selected P29 compiling faults; reuse exact named baseline/survival harness."""
import argparse,importlib.util,json
from pathlib import Path
H=Path(__file__).resolve().parent
S=importlib.util.spec_from_file_location('lean_named_harness',H.parent/'local_receivers27/mutate.py');M=importlib.util.module_from_spec(S);S.loader.exec_module(M)
M.M.PLAN=[
 ('ignore-factory-arity-site','factories','named_factory_requires_both_observed_ordinary_argument_lists','factories.rs','proof.arity != Some(arity.inner) || covered.contains(proof.path.as_str())','false && proof.arity != Some(arity.inner) || covered.contains(proof.path.as_str())'),
 ('ignore-member-arity-site','factories','named_factory_requires_both_observed_ordinary_argument_lists','factories.rs','m.arity == Some(arity.outer)','(true || m.arity == Some(arity.outer))'),
 ('erase-pointer-on-promotion-route','factories','named_go_factory_tracks_pointer_on_actual_unique_promotion_route','factories.rs','pointer_route || p.pointer','pointer_route'),
]
def check(repo,revision,target):
 r=M.check(repo,revision,target);r['named_baseline_harness_sha256']=r['verification_sha256'];r['verification_sha256']=M.M.ART.digest(Path(__file__));r['scope']='Three selected P29 factory call-site and embedding-route guards; compiled unchanged named baselines, compiled faults and actual assertion/survival. No whole-project claim. Shared dependencies read-only; measured post-link isolated allocation only.';return r
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('repository',type=Path);p.add_argument('revision');p.add_argument('target',type=Path);p.add_argument('output',type=Path);a=p.parse_args();r=check(a.repository.resolve(),a.revision,a.target.resolve());a.output.write_text(json.dumps(r,indent=2)+'\n')
