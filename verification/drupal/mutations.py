#!/usr/bin/env python3
"""Four chosen first-party compiled faults in isolated sources, never in the shared checkout."""
import json,sys,importlib.util
from pathlib import Path
here=Path(__file__).resolve().parent
path=here.parent/'framework_route_bodies/mutate.py'
s=importlib.util.spec_from_file_location('mutate',path);m=importlib.util.module_from_spec(s);s.loader.exec_module(m)
C='drupal_cases::'
FAULTS=[
 ('ignore-handler-type','../drupal_routes','&& n.metadata["drupalHandlerKind"] == "_controller"','',C+'exact_controller_source_and_warm_abstention'),
 ('accept-private-method','../drupal_routes','text(v, s) == "public"','true',C+'exact_controller_source_and_warm_abstention'),
 ('ignore-target-compiler-ownership','../drupal_routes','|| covered.contains(file.as_str())','',C+'separate_projects_and_compiler_owned_files_do_not_cross_link'),
 ('accept-source-with-wrong-method-separator','../drupal_routes','&& r.reference_name.contains("::")','',C+'exact_controller_source_and_warm_abstention'),
]
if __name__=='__main__':
    root,target,out=map(lambda x:Path(x).resolve(),sys.argv[1:]);base=root/'crates/indexer/tests'
    v=m.execute(root,target,'gin_chain',FAULTS,12,[base/'drupal_cases/mod.rs',base/'rest_evidence/mod.rs',*sorted((base/'gin_fixture').glob('*'))]);v['selector_sha256']=m.digest(Path(__file__));out.write_text(json.dumps(v,indent=2)+'\n');assert all(x['state']=='killed'for x in v['mutations'])
