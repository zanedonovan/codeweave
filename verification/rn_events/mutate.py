#!/usr/bin/env python3
"""Four scoped, compiled event-registration faults; not exhaustive mutation coverage."""
from importlib.util import module_from_spec,spec_from_file_location
from pathlib import Path
import hashlib
import json
import sys
ROOT=Path(__file__).resolve().parents[2]
spec=spec_from_file_location("runner",ROOT/"verification/sidekiq_nix/mutate.py")
runner=module_from_spec(spec)
spec.loader.exec_module(runner)
FAULTS=[
    ("accept-unregistered-android-module","native_mobile/events","if let Some(key) = &s.registration {","if let Some(key) = s.registration.as_ref().filter(|_| false) {"),
    ("ignore-declared-ios-supported-events","native_mobile/events/ios",".filter(|k| names.contains(k))",".filter(|_| true)"),
    ("drop-global-fanout-cap","native_mobile/events","const MAX_EVENT_PAIRS: usize = 256;","const MAX_EVENT_PAIRS: usize = usize::MAX;"),
    ("mislabel-wrapper-as-callback","native_mobile/events/javascript",'("possible_event_subscription", row)','("possible_event_callback", row)'),
]
if __name__=="__main__":
    src=ROOT/"crates/indexer/src"
    hashes={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted((src/"native_mobile/events").glob("*.rs"))}
    for p in [src/"native_mobile/events.rs",src/"native_mobile/js.rs",src/"native_mobile/legacy.rs",src/"native_mobile.rs",ROOT/"crates/indexer/tests/rn_events.rs"]:
        hashes[str(p.relative_to(ROOT))]=hashlib.sha256(p.read_bytes()).hexdigest()
    digest=hashlib.sha256(json.dumps(hashes,sort_keys=True).encode()).hexdigest()[:10]
    runner.main(FAULTS,"rn_events","cg-indexer-rn-events-"+digest,"Four compiling faults around declared send, registration, wrapper, and fanout only.")
    file=Path(sys.argv[sys.argv.index("--output")+1])
    receipt=json.loads(file.read_text())
    receipt["sourceSha256"]=hashes
    file.write_text(json.dumps(receipt,indent=2)+"\n")
