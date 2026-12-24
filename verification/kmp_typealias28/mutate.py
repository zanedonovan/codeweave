"""Three selected P28 guards, compiled against unchanged integration tests in private objects.

Uses the sealed P27 named-baseline and exact-assertion/survival harness. No normal
Cargo writes, no count for compiler errors, no claim of whole-project coverage.
"""
import argparse,importlib.util,json
from pathlib import Path
H=Path(__file__).resolve().parent
S=importlib.util.spec_from_file_location('lean_named_harness',H.parent/'local_receivers27/mutate.py')
M=importlib.util.module_from_spec(S);S.loader.exec_module(M)
M.M.PLAN=[
 ('kmp-ignore-provider-signatures','kotlin_package_collision',
  'local_kmp_alias::incompatible_alias_provider_and_ambiguous_source_set_retract_atomically',
  'jvm_imports/kmp/aliases.rs',
  '|| !expected\n                    .iter()\n                    .all(|(m, sig)| provider.methods.get(m) == Some(sig))',
  '|| false && !expected\n                    .iter()\n                    .all(|(m, sig)| provider.methods.get(m) == Some(sig))'),
 ('kmp-ignore-covered-endpoint','kotlin_package_collision',
  'local_kmp_alias::compiler_ownership_of_any_alias_endpoint_withholds_both_derived_references',
  'jvm_imports/kmp/aliases.rs', '.any(|p| covered.contains(p))', '.any(|p| false && covered.contains(p))'),
 ('luau-ignore-member-return-annotation','lua_table',
  'luau_closed_numeric_prototype_uses_fresh_local_not_unbound_structural_type',
  'lua_tables/constructed.rs',
  'if luau && (!luau_header(p, s, true) || !numeric_body(body))',
  'if luau && (false && !luau_header(p, s, true) || !numeric_body(body))'),
]

def check(repo,revision,target):
 r=M.check(repo,revision,target)
 r['named_baseline_harness_sha256']=r['verification_sha256']
 r['verification_sha256']=M.M.ART.digest(Path(__file__))
 r['scope']='Three selected P28 local alias/receiver guards. Exact named unchanged baselines, compiling mutants, assertion or survival. Shared dependencies read-only; measured post-link isolated allocation, not peak linker usage.'
 return r
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('repository',type=Path);p.add_argument('revision');p.add_argument('target',type=Path);p.add_argument('output',type=Path);a=p.parse_args()
 r=check(a.repository.resolve(),a.revision,a.target.resolve());a.output.write_text(json.dumps(r,indent=2)+'\n')
