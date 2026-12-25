"""Fail native CI early when repository source fixtures are incomplete."""

import os
import posixpath
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
INCLUDE = re.compile(r"\binclude(?:_str|_bytes)?\s*!\s*\(")
LITERAL = re.compile(r'\s*"([^"\n]+)"\s*\)')
GENERATED = re.compile(r'\s*concat!\s*\(\s*env!\s*\(\s*"OUT_DIR"\s*\)\s*,\s*"[^"\n]+"\s*\)\s*\)')
NOMINAL = "crates/indexer/tests/nominal_chains.rs"
NOMINAL_INCLUDE = re.compile(r'\s*concat!\s*\(\s*"fixtures/nominal_chains/"\s*,\s*\$n\s*\)\s*\)')
NOMINAL_USE = re.compile(r'\bsrc!\s*\(\s*"([^"\n]+)"\s*\)')
REPLAY_INPUTS = (
    "verification/kotlin_rn28/fixture/android/bridge/BluetoothModule.kt",
    "verification/kotlin_rn28/fixture/android/bridge/BluetoothPackage.java",
    "verification/kotlin_rn28/fixture/index.ts",
    "verification/kotlin_rn28/fixture/package.json",
    "verification/scip_go29/fixture/cart.go",
    "verification/scip_go29/fixture/go.mod",
    "verification/scip_go29/fixture/ledger.go",
)


def tracked_paths(root):
    raw = subprocess.check_output(["git", "ls-files", "-z"], cwd=root)
    return {os.fsdecode(path) for path in raw.split(b"\0") if path}


def source_targets(owner, text):
    for match in INCLUDE.finditer(text):
        start = match.end()
        literal = LITERAL.match(text, start)
        if literal:
            yield literal.group(1)
        elif owner == NOMINAL and NOMINAL_INCLUDE.match(text, start):
            for call in NOMINAL_USE.finditer(text):
                yield "fixtures/nominal_chains/" + call.group(1)
        elif GENERATED.match(text, start):
            continue
        else:
            line = text.count("\n", 0, match.start()) + 1
            raise ValueError(f"{owner}:{line}: unsupported compile-time include form")


def require_tracked(root, tracked, owner, literal):
    path = posixpath.normpath(posixpath.join(posixpath.dirname(owner), literal))
    if posixpath.isabs(literal) or "\\" in literal or path == ".." or path.startswith("../"):
        raise ValueError(f"{owner}: include escapes repository: {literal}")
    if path not in tracked:
        raise ValueError(f"{owner}: fixture not tracked: {path}")
    target = root / path
    if not target.is_file() or target.resolve() != target:
        raise ValueError(f"{owner}: fixture not materialized as a regular file: {path}")


class FixtureInputs(unittest.TestCase):
    def test_tracked_compile_time_and_replay_inputs(self):
        tracked = tracked_paths(ROOT)
        for owner in sorted(path for path in tracked if path.endswith(".rs")):
            for literal in source_targets(owner, (ROOT / owner).read_text(encoding="utf-8")):
                require_tracked(ROOT, tracked, owner, literal)
        for path in REPLAY_INPUTS:
            require_tracked(ROOT, tracked, "fixture-manifest", path)

    def test_untracked_decoy_and_missing_tracked_file_fail(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work).resolve()
            (root / "fixture.txt").write_text("decoy", encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "fixture not tracked"):
                require_tracked(root, set(), "sample.rs", "fixture.txt")
            require_tracked(root, {"fixture.txt"}, "sample.rs", "fixture.txt")
            with self.assertRaisesRegex(ValueError, "not materialized"):
                require_tracked(root, {"missing.txt"}, "sample.rs", "missing.txt")
            with self.assertRaisesRegex(ValueError, "escapes repository"):
                require_tracked(root, set(), "sample.rs", "../outside.txt")

    def test_literal_and_explicit_generated_forms(self):
        self.assertEqual(list(source_targets("x.rs", 'include_str!("a.txt"); include_bytes!("b.bin")')), ["a.txt", "b.bin"])
        self.assertEqual(list(source_targets("x.rs", 'include!(concat!(env!("OUT_DIR"), "/generated.rs"))')), [])
        with self.assertRaisesRegex(ValueError, "unsupported compile-time include"):
            list(source_targets("x.rs", "include_str!(input)"))
