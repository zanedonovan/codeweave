"""Compile chosen guard faults in an immutable source snapshot against real test dependencies."""
import argparse
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import subprocess
import tarfile
import tempfile

H=Path(__file__).resolve().parent
S=H.parent/'framework_route_bodies/mutate.py'
spec=importlib.util.spec_from_file_location('lane',S)
lane=importlib.util.module_from_spec(spec);spec.loader.exec_module(lane)
DEFAULT='''let imported = (owner.0.clone(), path.clone());
                        if opaque.contains(&imported) {
                            return None;
                        }
                        let pkgs = packages.get(&imported)?;
                        if pkgs.len() != 1 {
                            return None;
                        }
                        (*pkgs.first()?).to_string()'''
PLAN=[
 ('goframe',3,[
    ('accept-private-method','../goframe/signature','!name.chars().next()?.is_uppercase()','false','reflected_signature_veto_and_late_meta_are_recomputed'),
    ('guess-unknown-default-package','../goframe',DEFAULT,"path.rsplit('/').next()?.to_string()",'import_names_use_declared_packages_and_uncertain_handlers_still_compete'),
 ]),
 ('gin_chain',13,[
    ('uninitialized-canonical-engine','../gin/syntax','|| origin == Origin::Canonical','','initialized_external_engine_and_local_composite_are_distinct'),
 ]),
]
def digest(p):
    with open(p,'rb')as f:return hashlib.file_digest(f,'sha256').hexdigest()
def measure(repo,revision,target):
    rev=subprocess.check_output(['git','-C',repo,'rev-parse',revision+'^{commit}'],text=True).strip()
    raw=subprocess.check_output(['git','-C',repo,'archive',rev,'crates/indexer'])
    results={}
    with tempfile.TemporaryDirectory()as d:
        path=Path(d)
        with tarfile.open(fileobj=io.BytesIO(raw))as tf:tf.extractall(path,filter='data')
        for suite,n,faults in PLAN:
            results[suite]=lane.execute(path,target,suite,faults,n)
            assert all(x['state']=='killed' for x in results[suite]['mutations'])
    return {'subject':rev,'runner_sha256':digest(__file__),'support_sha256':digest(S),'suites':results,'scope':'Three chosen compiled source faults; actual unmodified baseline suite and exact targeted assertion. Shared dependencies read only; no mutation score extrapolation.'}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('repository',type=Path);p.add_argument('revision');p.add_argument('target',type=Path);p.add_argument('output',type=Path);a=p.parse_args()
    res=measure(a.repository.resolve(),a.revision,a.target.resolve());a.output.write_text(json.dumps(res,indent=2)+'\n')
