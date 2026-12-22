#!/usr/bin/env python3
"""Four compiled, isolated source-site qualification faults."""
from importlib.util import module_from_spec,spec_from_file_location
from pathlib import Path
import hashlib,json,sys
ROOT=Path(__file__).resolve().parents[2]
spec=spec_from_file_location("runner",ROOT/"verification/sidekiq_nix/mutate.py")
runner=module_from_spec(spec);spec.loader.exec_module(runner)
FAULTS=[
    ("register-unverified-site", "native_mobile/sites", '"registrationVerified":false', '"registrationVerified":true'),
    ("admit-nongeneric-kotlin-spelling","native_mobile/expo",'r.kind == "AsyncFunction" && r.has_type_arguments','r.kind == "AsyncFunction"'),
    ("ignore-kotlin-char-vs-string","native_mobile/expo",'!swift && arg.kind() != "string_literal"','false && !swift && arg.kind() != "string_literal"'),
    ("publish-tentative-sites-in-unrelated-package","native_mobile",'u.sites.iter().filter(|s| cx.allowed(s.family))','u.sites.iter()'),
]
if __name__=="__main__":
    paths=[ROOT/"crates/indexer/src"/(f+".rs") for f in ("native_mobile","native_mobile/sites","native_mobile/legacy","native_mobile/expo","resolution")]
    paths.append(ROOT/"crates/indexer/tests/native_registration_sites.rs")
    hashes={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}
    tag=hashlib.sha256(json.dumps(hashes,sort_keys=True).encode()).hexdigest()[:10]
    runner.main(FAULTS,"native_registration_sites","cg-native-sites-"+tag,"Four targeted compiled faults; not exhaustive mutation coverage")
    file=Path(sys.argv[sys.argv.index("--output")+1])
    data=json.loads(file.read_text());data["sourceSha256"]=hashes
    file.write_text(json.dumps(data,indent=2)+"\n")
