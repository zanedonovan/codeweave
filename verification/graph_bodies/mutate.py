#!/usr/bin/env python3
"""Independent compiled mutations: actual site, directional path, graph-limit and minimum-depth decision points, not a global score."""
import argparse,hashlib,io,json,os,subprocess,tarfile,tempfile
from pathlib import Path
W='bounded_graph_walks_preserve_distinct_sites_kind_filters_real_paths_and_owners'
D='depth_bounded_dfs_reopens_vertex_when_later_path_is_shorter'
S='graph_site_cap_does_not_create_phantom_endpoint_or_hide_omission'
FAULTS=[
 ('collapse-parallel-site-on-visited-node','let fresh_edge = show_edge && !result.seen_edges.contains(&e.ordinal);','let fresh_edge = show_edge && !result.nodes.contains_key(id) && !result.seen_edges.contains(&e.ordinal);',W),
 ('overshoot-vertex-cap','result.nodes.len() >= opts.limit','result.nodes.len() > opts.limit',W),
 ('dfs-never-reopens-shorter-path','best_depth.get(id).is_none_or(|old| depth < *old)','!best_depth.contains_key(id)',D),
 ('ignore-incoming-type-hierarchy','for direction in [LocalDirection::Outgoing, LocalDirection::Incoming]','for direction in [LocalDirection::Outgoing, LocalDirection::Outgoing]',W),
 ('ignore-path-edge-kind-filter','(kinds.is_empty() || kinds.contains(&e.kind)) && seen.insert(&e.target)','seen.insert(&e.target)',W),
 ('silent-edge-cap-omission','result.truncated = true;\n                        continue;','continue;',S),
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
  if base.returncode or 'test result: ok.' not in base.stdout or not all(('test '+t+' ... ok') in base.stdout for t in (W,D,S)):raise RuntimeError('invalid baseline: '+base.stdout[-1500:])
  rows=[]
  for label,old,new,test in FAULTS:
   path=d/'crates/core/src/graph_algorithms.rs';s=path.read_text()
   if s.count(old)!=1:raise RuntimeError(f'{label} ambiguous mutation')
   path.write_text(s.replace(old,new))
   try:r=run([test,'--','--exact'])
   finally:path.write_text(s)
   if not r.returncode and '1 passed; 0 failed' in r.stdout:state='survived'
   elif r.returncode and f'test {test} ... FAILED' in r.stdout and '0 passed; 1 failed' in r.stdout:state='killed'
   else:raise RuntimeError(f'{label} invalid mutant: '+r.stdout[-1300:])
   rows.append({'fault':label,'outcome':state,'failing_test':test if state=='killed' else None});print(rows[-1],flush=True)
 a.output.write_text(json.dumps({'product_revision':rev,'script_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),'scope':'Six selected compiled faults in Rust local graph walks and path handling, not a global mutation or coverage measure. Each fault must compile and fail the named behavioral control.','baseline':next(line for line in base.stdout.splitlines() if line.startswith('test result: ok.')),'cases':rows},indent=2)+'\n')
 if any(r['outcome']!='killed' for r in rows):raise SystemExit(1)
if __name__=='__main__':main()
