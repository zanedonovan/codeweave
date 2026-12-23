"""Keep named counterfactuals separate from the historical workspace mutation score."""
import importlib.util,json,sys
from pathlib import Path
H=Path(__file__).resolve().parent
sp=importlib.util.spec_from_file_location('lane',H.parent/'framework_route_bodies/mutate.py');lane=importlib.util.module_from_spec(sp);sp.loader.exec_module(lane)
C='mybatis_includes_select_only_a_compatible_source_variant'
F='../java_wiring/fragments'
faults=[('discard-known-vendor',F,'.get(&Some(db.to_owned()))','.get(&None)',C),('treat-single-vendor-as-unconditional',F,'None if self.definitions.len() == 1 => self.definitions.get(&None)','None if self.definitions.len() == 1 => self.definitions.values().next()',C)]
if __name__=='__main__':
    root,target,out=map(lambda s:Path(s).resolve(),sys.argv[1:]);measure=lane.execute(root,target,'java_wiring',faults,15)
    out.write_text(json.dumps(dict(driver_sha256=lane.digest(Path(__file__)),suite=measure),indent=2)+'\n')
    assert all(x['state']=='killed' for x in measure['mutations'])
