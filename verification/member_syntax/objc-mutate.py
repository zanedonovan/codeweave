#!/usr/bin/env python3
"""Source/result evidence faults; failure before a test assertion is not a kill."""
from pathlib import Path
from importlib.util import module_from_spec,spec_from_file_location
import hashlib,json,sys
ROOT=Path(__file__).resolve().parents[2]
spec=spec_from_file_location('mut',ROOT/'verification/sidekiq_nix/mutate.py');runner=module_from_spec(spec);spec.loader.exec_module(runner)
sub='cpp_links/objc/chains'
faults=[
    ('invent-runtime-confirmation',sub,'"runtimeVerified":false','"runtimeVerified":true'),
    ('ignore-literal-nil',sub,'"indexedFactoryBodyReturnsNil":nil_body(body,s)','"indexedFactoryBodyReturnsNil":false'),
    ('erase-instance-selector-sign',sub,'class_method: false,','class_method: true,'),
    ('stop-before-inherited-selector',sub,'owner = c.base.as_deref()?;','return None;'),
]
paths=[ROOT/'crates/indexer/src/cpp_links/objc.rs', ROOT/'crates/indexer/src'/f'{sub}.rs',ROOT/'crates/indexer/tests/objc_factory_selectors.rs']
hashes={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}
tag=hashlib.sha256(str(hashes).encode()).hexdigest()[:10]
runner.main(faults,'objc_factory_selectors','cg-objc-factory-sites-'+tag,'Four selected source-level mutations for static nested ObjC selectors, not exhaustive.')
p=Path(sys.argv[sys.argv.index('--output')+1]);v=json.loads(p.read_text());v['sourceSha256']=hashes;p.write_text(json.dumps(v,indent=2)+'\n')
