"""Target the two guards made necessary by actual Java counterexamples."""
import importlib.util,json,sys,subprocess
from pathlib import Path
H=Path(__file__).resolve().parent
sp=importlib.util.spec_from_file_location('mutation',H.parent/'framework_route_bodies/mutate.py');m=importlib.util.module_from_spec(sp);sp.loader.exec_module(m)
C='legacy_hierarchy_must_exist_remain_unique_and_stay_within_one_java_source_root'
faults=[('accept-arbitrary-unresolved-base','../spring_events/legacy','let Some(class) = self.0.get(current) else {\n                return false;','let Some(class) = self.0.get(current) else {\n                return true; ',C),('ignore-legacy-method-visibility','../spring_events/legacy','|| !has(m, "public")','|| false',C)]
if __name__=='__main__':
    root,target,out=map(lambda a:Path(a).resolve(),sys.argv[1:]);x=m.execute(root,target,'spring_events',faults,4)
    out.write_text(json.dumps(dict(driver_sha256=m.digest(Path(__file__)),suite=x),indent=2)+'\n')
    assert all(v['state']=='killed'for v in x['mutations'])
