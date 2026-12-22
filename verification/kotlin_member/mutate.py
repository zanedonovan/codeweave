#!/usr/bin/env python3
"""Check three bounded parser faults plus the actual JVM publication route.

The guard runs in a small standalone test crate linked to the identical
pinned grammar/deps. The JVM fault runs the repository's graph integration
test in a disposable copy of the complete indexer.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
GUARD = ROOT / "crates/kernel/src/kotlin/terminal_member.rs"
JVM = ROOT / "crates/indexer/src/jvm_imports.rs"
FAULTS = [
    ("allow-33-class-edits", "const MAX_SITES: usize = 32;", "const MAX_SITES: usize = 33;"),
    ("count-utf8-bytes-as-utf16-columns",
     "source.get(line_start..at)?.encode_utf16().count()", "at - line_start"),
    ("admit-unsupported-block-method",
     '|| function_body.child_count() != 2\n        || function_body.child(0)?.kind() != "="\n        || !function_body.child(1)?.is_named()',
     ""),
]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def isolated_guard(target):
    with tempfile.TemporaryDirectory() as w:
        w = Path(w)
        src = w / "src"
        src.mkdir()
        (w / "Cargo.toml").write_text(
            '[workspace]\nresolver="2"\n[package]\nname="kotlin-guard-probe"\n'
            'version="0.1.0"\nedition="2021"\n[dependencies]\n'
            f'cg-kernel={{path={json.dumps(str(ROOT / "crates/kernel"))}}}\n'
            'tree-sitter="=0.25.10"\n')
        shutil.copy2(ROOT / "Cargo.lock", w / "Cargo.lock")
        shutil.copy2(HERE / "guard_tests.rs", src / "lib.rs")
        shutil.copy2(ROOT / "crates/kernel/src/limits.rs", src / "limits.rs")
        subject = src / "terminal_member.rs"
        original = GUARD.read_text()
        subject.write_text(original)
        env = dict(os.environ, CARGO_TARGET_DIR=str(target))
        def run(*extra):
            return subprocess.run(["cargo", "test", "--offline", "--lib", *extra], cwd=w, env=env,
                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=600)
        # Bind this disposable package against the already locked workspace deps.
        base = run("--no-run")
        if base.returncode:
            raise RuntimeError(base.stdout[-1600:])
        base = run("--locked")
        if base.returncode or "test result: ok. 3 passed;" not in base.stdout:
            raise RuntimeError(base.stdout[-1600:])
        results = []
        for name, old, new in FAULTS:
            assert original.count(old) == 1, (name, "anchor changed")
            subject.write_text(original.replace(old, new))
            r = run("--locked")
            failed = [line[5:-11] for line in r.stdout.splitlines()
                      if line.startswith("test ") and line.endswith(" ... FAILED")]
            if r.returncode and not failed:
                raise RuntimeError(r.stdout[-1600:])
            results.append({"mutant": name, "state": "killed" if failed else "survived", "failingTests": failed})
        return results


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--target", required=True, type=Path)
    p.add_argument("--output", required=True, type=Path)
    a = p.parse_args()
    target, out = a.target.resolve(), a.output.resolve()
    rows = isolated_guard(target)
    spec = importlib.util.spec_from_file_location("indexer_runner", ROOT / "verification/sidekiq_nix/mutate.py")
    runner = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(runner)
    with tempfile.TemporaryDirectory() as tmp:
        result = Path(tmp) / "jvm.json"
        sys.argv = [sys.argv[0], "--root", str(ROOT), "--target", str(target), "--output", str(result)]
        runner.main([("ignore-certified-JVM-class", "jvm_imports", "(if repaired {", "(if false && repaired {")],
                    "kotlin_package_collision", "cg-kotlin-jvm-route-probe-" + sha(JVM)[:10],
                    "Source-backed collision publication")
        rows.extend(json.loads(result.read_text())["mutations"])
    receipt = {"scope": "Three selected parser-module mutations and one real indexer graph route; not exhaustive.",
               "sourceSha256": {str(v.relative_to(ROOT)): sha(v) for v in (GUARD, JVM, HERE / "guard_tests.rs")},
               "baseline": "passed", "mutations": rows}
    out.write_text(json.dumps(receipt, indent=2) + "\n")
    if not all(row["state"] == "killed" for row in rows):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
