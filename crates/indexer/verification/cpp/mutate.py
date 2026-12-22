#!/usr/bin/env python3
"""Four focused, compiling source faults. These are not exhaustive mutation coverage."""
from importlib.util import module_from_spec, spec_from_file_location
import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
spec = spec_from_file_location("mutation_runner", ROOT / "verification/sidekiq_nix/mutate.py")
runner = module_from_spec(spec)
spec.loader.exec_module(runner)

FAULTS = [
    ("hidden-nonvirtual-base", "cpp_links", "m.overridable && m.sig == d.sig", "m.sig == d.sig"),
    ("ignore-default-variadic-overloads", "cpp_links",
     "if target.unknown_overloads.contains(&c.method)", "if false && target.unknown_overloads.contains(&c.method)"),
    ("resolve-shadowed-objc-receiver", "cpp_links/objc",
     "if blocked.contains(receiver)", "if false && blocked.contains(receiver)"),
    ("collapse-objc-instance-and-class-selector", "cpp_links/objc", '"+" => true,', '"+" => false,'),
]
if __name__ == "__main__":
    src = ROOT / "crates/indexer"
    paths = ["src/cpp_links.rs", "src/cpp_links/objc.rs", "src/cpp_links/scan.rs", "tests/cpp_links.rs"]
    hashes = {p: hashlib.sha256((src / p).read_bytes()).hexdigest() for p in paths}
    # Separate revisions must not share mutated binary caches or test executables.
    key = hashlib.sha256(json.dumps(hashes, sort_keys=True).encode()).hexdigest()[:10]
    runner.main(FAULTS, "cpp_links", f"cg-indexer-cpp-objc-mutation-{key}",
                "Four selected dispatch-identity and scope faults; not an exhaustive score.")
    dest = Path(sys.argv[sys.argv.index("--output") + 1])
    receipt = json.loads(dest.read_text())
    receipt["sourceSha256"] = hashes
    dest.write_text(json.dumps(receipt, indent=2) + "\n")
