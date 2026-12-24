"""Three predeclared live guard faults; named unchanged integration assertions."""
import argparse,hashlib,importlib.util,inspect,json
from pathlib import Path
H=Path(__file__).resolve().parent
S=importlib.util.spec_from_file_location('lean_named_harness',H.parent/'local_receivers27/mutate.py');M=importlib.util.module_from_spec(S);S.loader.exec_module(M)
M.M.PLAN=[
 ('ignore-package-boundary','zustand_actions','literal_exact_action_owner_and_warm_manifest_path',
  'frontend_stores/zustand.rs','self.scopes.get(&target) != Some(owner)','false && self.scopes.get(&target) != Some(owner)'),
 ('ignore-observed-store-replacement','zustand_actions','exact_alias_shadow_arity_escape_and_unrelated_ownership',
  'frontend_stores/zustand.rs','poison.contains(&(path.to_owned(), name.to_owned()))','(false && poison.contains(&(path.to_owned(), name.to_owned())))'),
 ('ignore-local-action-getter-shadow','zustand_actions','exact_alias_shadow_arity_escape_and_unrelated_ownership',
  'frontend_stores/zustand.rs','if get_shadow {\n            continue;','if false && get_shadow {\n            continue;'),
]
# Initial predeclared invocation exceeded the existing shared 250MiB cap.
# The same compiled baseline/fault flags and assertion checks must run again.
# Only this separately authorized Zustand run gets 275MiB. Preserve the
# unchanged historical shared harness and verify one exact cap-anchor edit.
HISTORICAL_CAP=250*1024**2
REPLAY_CAP=275*1024**2
source=inspect.getsource(M.check)
assert source.count('alloc<=250*1024**2')==1
adjusted=source.replace('alloc<=250*1024**2','alloc<=275*1024**2')
exec(compile(adjusted,str(Path(M.__file__)), 'exec'),M.__dict__)
def check(repo,revision,target):
 r=M.check(repo,revision,target);r['named_baseline_harness_sha256']=r['verification_sha256'];r['verification_sha256']=M.M.ART.digest(Path(__file__));r['scope']='Three selected Zustand source-authority/observed-escape/lexical-shadow guards. Actual compiled unchanged named baselines, compiled faults and assertion or survival, not a whole-project score. Shared dependencies read only; measured post-link isolated allocation only.'
 r['initial_setup']={'driver_sha256':'a24dcf8bd22b52b55a3724654366c2c51f568cb82fca97303e732b9184a22ef9','rc':1,'guard':'ignore-package-boundary','measured_private_bytes':269549568,'cap_bytes':HISTORICAL_CAP,'credited_mutants':0,'reason':'measured post-link allocation exceeded the original cap; setup aborted; temp retired'}
 r['interrupted_replay']={'driver_sha256':'2dad20b9d7bac9c44b76be72703b001e5e67c01368736e64cfe74db204210322','observed_console':['ignore-package-boundary passed','ignore-package-boundary killed_expected_assertion','ignore-observed-store-replacement passed','ignore-observed-store-replacement killed_expected_assertion'],'terminal_receipt':False,'credited_mutants':0,'reason':'cloud environment disconnected and recovery timed out; exact reattach found no runner, no final JSON, no temporary mutation directory; third result unobserved'}
 r['replay_cap_bytes']=REPLAY_CAP
 r['replay_only_cap_function_sha256']=hashlib.sha256(adjusted.encode()).hexdigest()
 r['max_measured_private_bytes']=max(row['measured_private_bytes']for row in r['rows'])
 return r
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('repository',type=Path);p.add_argument('revision');p.add_argument('target',type=Path);p.add_argument('output',type=Path);a=p.parse_args();r=check(a.repository.resolve(),a.revision,a.target.resolve());a.output.write_text(json.dumps(r,indent=2)+'\n')
