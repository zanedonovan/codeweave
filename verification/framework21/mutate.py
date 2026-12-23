"""Small preselected source-bound changes, each compiled against the same executable regression suite."""
import importlib.util,json,sys
from pathlib import Path
H=Path(__file__).resolve().parent
S=H.parent/'framework_route_bodies/mutate.py'
spec=importlib.util.spec_from_file_location('routes',S);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
N='mount_navigation_keeps_bare_handler_and_fails_closed_for_source_conflicts'
W='swiftpm_wrapper_observations_require_real_target_unique_type_and_declaration_source'
F=[
 ('admit_nonexistent_forChild','mounts','|| text(fun.child_by_field_name("property")?, src) != "register"','|| !matches!(text(fun.child_by_field_name("property")?, src),"register"|"forChild")',N),
 ('retain_first_competing_mount','mounts','let Some([(path, mount)]) = mounts.get(owner).map(Vec::as_slice)','let Some((path, mount)) = mounts.get(owner).and_then(|v|v.first())',N),
 ('treat_nonwrapper_as_declaration','swift_wrappers','wrapper: wrapper && has_value','wrapper: has_value',W),
]
if __name__=='__main__':
 root,target,out=map(lambda x:Path(x).resolve(),sys.argv[1:]);d=m.execute(root,target,'react_routes',F,8,tuple((H/'runtime').glob('*.ts')))
 d['driver_sha256']=m.digest(Path(__file__));out.write_text(json.dumps(d,indent=2)+'\n');assert all(x['state']=='killed'for x in d['mutations'])
