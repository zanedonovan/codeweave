#!/usr/bin/env python3
"""Actual compiled parser and publication guards; survivors and build errors are not kills."""
from importlib.util import module_from_spec,spec_from_file_location
from pathlib import Path
import argparse,hashlib,json,sys,tempfile
ROOT=Path(__file__).resolve().parents[2]
def module(name,file):
    spec=spec_from_file_location(name,ROOT/file);m=module_from_spec(spec);spec.loader.exec_module(m);return m
k=module('kguard','verification/kotlin_member/mutate.py'); idx=module('indexer','verification/sidekiq_nix/mutate.py')
FAULTS=[
    ('lose-C++-arg-type-proof','cpp_links','|| m.sig.params != c.args','|| false'),
    ('publish-concrete-virtual-target','cpp_links','|| m.overridable\n','|| false\n'),
    ('ignore-default-package-ambiguity','jvm_imports/companion','names.iter().all(|n| self.names.get(n) == Some(&1))','true'),
]
p=argparse.ArgumentParser();p.add_argument('--target',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
target=a.target.resolve();d=a.output.resolve()
rows=k.isolated_guard(target)
paths=[ROOT/'crates/indexer/src'/f'{s}.rs' for s in ['cpp_links','cpp_links/scan','cpp_links/parameter_call','jvm_imports','jvm_imports/companion']]+[k.GUARD,k.HERE/'guard_tests.rs',ROOT/'crates/indexer/tests/native_member_syntax.rs']
hashes={str(p.relative_to(ROOT)):k.sha(p) for p in paths}
tag=hashlib.sha256(json.dumps(hashes,sort_keys=True).encode()).hexdigest()[:10]
with tempfile.TemporaryDirectory() as tmp:
    rec=Path(tmp)/'indexer.json';sys.argv=[sys.argv[0],'--root',str(ROOT),'--target',str(target),'--output',str(rec)]
    idx.main(FAULTS,'native_member_syntax','cg-member-syntax-'+tag,'Actual domain probes')
    rows+=json.loads(rec.read_text())['mutations']
d.write_text(json.dumps(dict(scope='Six intentionally selected semantic changes, not all code mutations.',sourceSha256=hashes,mutations=rows),indent=2)+'\n')
if not all(row['state']=='killed' for row in rows):raise SystemExit(1)
