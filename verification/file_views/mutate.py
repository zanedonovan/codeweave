#!/usr/bin/env python3
"""Independent compiled mutations: actual file-window and anchored source-identity decision points, not a global score."""
import argparse,hashlib,io,json,os,subprocess,tarfile,tempfile
from pathlib import Path
WINDOW='file_pages_distinguish_eof_and_unavailable_and_preserve_bounded_utf8'
DECL='crate_anchored_symbol_requires_declared_rust_path_even_for_same_qualified_name'
FAULTS=[
 ('exclude-last-line','file_window',".count() + 1;",".count();",WINDOW),
 ('classify-last-line-past-eof','file_window','let past = start > total;','let past = start >= total;',WINDOW),
 ('ignore-zero-line-budget','file_window','.take(limit) {','.take(limit.max(1)) {',WINDOW),
 ('silently-report-uncropped-file','file_window','"byteTruncated":clipped','"byteTruncated":false',WINDOW),
 ('resolve-foreign-legacy-identity-on-crate-query','search','            "id=?2"','            "id=?2 OR qname=?2 OR qname=?3"',DECL),
 ('accept-mislabeled-non-rust-metadata','search',"name=?7 AND language='rust' AND {pred}","name=?7 AND {pred}",DECL),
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
  if base.returncode or 'test result: ok.' not in base.stdout or not all(('test '+t+' ... ok') in base.stdout for t in (WINDOW,DECL)):raise RuntimeError('invalid baseline: '+base.stdout[-1500:])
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
 a.output.write_text(json.dumps({'product_revision':rev,'script_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),'scope':'Six scoped faults in production Rust file-window and anchored-identity logic; no first-party code outside cg-core mutated. Independent from storage/configuration and project-wide mutation totals.','baseline':next(line for line in base.stdout.splitlines() if line.startswith('test result: ok.')),'cases':rows},indent=2)+'\n')
 if any(r['outcome']!='killed' for r in rows):raise SystemExit(1)
if __name__=='__main__':main()
