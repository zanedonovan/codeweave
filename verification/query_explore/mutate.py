#!/usr/bin/env python3
"""Independent compiled mutations: six actual scoped-search decision points, not a global score."""
import argparse,hashlib,io,json,os,subprocess,tarfile,tempfile
from pathlib import Path
C='scoped_typo_fallback_and_prelimit_generated_ranking'
FAULTS=[
 ('limit-before-source-priority','search','ORDER BY cg_generated(n.path),n.path,n.start_line,n.id LIMIT {limit}','ORDER BY n.path,n.start_line,n.id LIMIT {limit}',C),
 ('rank-fuzzy-by-path-instead-of-distance','search','ORDER BY hits.dist,cg_generated(n.path),','ORDER BY cg_generated(n.path),',C),
 ('allow-two-edits-in-three-character-query','search','if len <= 4 { 1 } else { 2 }','if len < 3 { 1 } else { 2 }',C),
 ('ignore-input-dialect-specific-kind','query_syntax','parse_with_kinds(s, &["native_registration_site"])','parse_with_kinds(s, &[])','native_registration_filter_retains_type_and_scope'),
 ('fold-case-inside-case-sensitive-distance','query_syntax','    if a == b {','    if a.eq_ignore_ascii_case(b) {','bounded_utf16_distance_matches_small_full_matrix_and_saturates'),
 ('rewrite-quoted-path-as-arity','query_syntax','return s.into();','return head.into();','spelling_normalization_cannot_rewrite_filter_values_or_paths'),
]
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('repository',type=Path);p.add_argument('revision');p.add_argument('output',type=Path);a=p.parse_args()
 root=a.repository.resolve()
 rev=subprocess.check_output(['git','-C',root,'rev-parse',a.revision+'^{commit}'],text=True).strip()
 with tempfile.TemporaryDirectory() as work:
  scratch=Path(work);d=scratch/'source';d.mkdir();tar=subprocess.check_output(['git','-C',root,'archive',rev,'Cargo.toml','Cargo.lock','crates'])
  with tarfile.open(fileobj=io.BytesIO(tar),mode='r:') as t:t.extractall(d,filter='data')
  env=dict(os.environ,CARGO_TARGET_DIR=str(scratch/'build'),CARGO_INCREMENTAL='0',CARGO_BUILD_JOBS='2',CARGO_PROFILE_DEV_DEBUG='0',CARGO_PROFILE_TEST_DEBUG='0')
  # If an unrelated first-party package is added in future, source is still frozen by git.
  cmd=['cargo','test','--offline','--locked','-p','cg-core','--test','contract_boundaries']
  def run(args):
   return subprocess.run(cmd+args,cwd=d,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=300)
  base=run([])
  if base.returncode or '8 passed; 0 failed' not in base.stdout:raise RuntimeError('invalid baseline: '+base.stdout[-1500:])
  rows=[]
  for label,name,old,new,test in FAULTS:
   path=d/'crates/core/src'/f'{name}.rs';s=path.read_text()
   if s.count(old)!=1:raise RuntimeError(f'{label} ambiguous mutation')
   path.write_text(s.replace(old,new))
   try:r=run([test,'--','--exact'])
   finally:path.write_text(s)
   if not r.returncode and '1 passed; 0 failed' in r.stdout:state='survived'
   elif r.returncode and f'test {test} ... FAILED' in r.stdout and '0 passed; 1 failed' in r.stdout:state='killed'
   else:raise RuntimeError(f'{label} invalid mutant: '+r.stdout[-1300:])
   rows.append({'fault':label,'outcome':state,'failing_test':test if state=='killed' else None});print(rows[-1],flush=True)
 a.output.write_text(json.dumps({'product_revision':rev,'script_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),'scope':'Six specific compiled faults, one selected integration test per fault after clean eight-test baseline. No first-party code outside cg-core mutated.','baseline':'8 passed','cases':rows},indent=2)+'\n')
 if any(r['outcome']!='killed' for r in rows):raise SystemExit(1)
if __name__=='__main__':main()
