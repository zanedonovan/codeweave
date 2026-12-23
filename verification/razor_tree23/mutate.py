"""Private recompilation of three actual graph-scope guards, over unchanged integration tests."""
import importlib.util,json,sys
from pathlib import Path
H=Path(__file__).resolve().parent
sp=importlib.util.spec_from_file_location('mut',H.parent/'framework_route_bodies/mutate.py');m=importlib.util.module_from_spec(sp);sp.loader.exec_module(m)
C='razor_import_ownership_tracks_scope_shadow_and_fresh_without_executing_a_project'
D='razor_page_import_and_target_must_all_be_non_scip_evidence'
faults=[('ignore-competing-page-namespace','../mediatr/razor','if candidates.iter().any(|(ns, _, _)|','if false && candidates.iter().any(|(ns, _, _)|',C),('ignore-compiler-owned-ancestor-import','../mediatr/razor','m.is_file() && !covered.contains(name) &&','m.is_file() &&',D),('accept-ineligible-folder-namespace','../mediatr/razor','if relative\n','if false && relative\n',C)]
if __name__=='__main__':
    root,target,out=map(lambda a:Path(a).resolve(),sys.argv[1:]);v=m.execute(root,target,'mediatr',faults,14);out.write_text(json.dumps(dict(driver_sha256=m.digest(Path(__file__)),suite=v),indent=2)+'\n');assert all(r['state']=='killed' for r in v['mutations'])
