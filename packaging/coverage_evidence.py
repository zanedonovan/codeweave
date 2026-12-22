#!/usr/bin/env python3
"""Verify workspace coverage evidence comes from this exact clean candidate, before the 100% gate."""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import subprocess


ROOT = Path(__file__).resolve().parents[1]
# Reviewed source declarations only; LLVM reported no local executable counters.
# Changes invalidate the exception. These bytes are NOT credited as hit lines.
DECLARATIONS = {
    "crates/core/src/lib.rs": "79844de24f196a7b29e06560391e691fb6fd5d96994776d89178912aa904ffa2",  # module exports and literal constant
    "crates/core/src/model.rs": "08074b3bdffe2f8926ae41fbc75175b90888ce1e04ee3dc513d5352bc4f1dee8",  # DTO fields and derives, no hand-written bodies
}


def check_declaration(root, path):
    expected = DECLARATIONS.get(path)
    if expected is None:
        return False
    source = root / path
    return (not source.is_symlink() and source.is_file()
            and hashlib.sha256(source.read_bytes()).hexdigest() == expected)


def verify(report, revision, root=ROOT):
    if not re.fullmatch(r"[a-f0-9]{40}", revision) or report.get("commit") != revision:
        raise ValueError("coverage report does not name this exact candidate commit")
    missing = report.get("not_in_export")
    rows = report.get("per_file")
    if not isinstance(missing, list) or not isinstance(rows, dict) or not rows:
        raise ValueError("coverage inventory is missing")
    if not all(isinstance(s, str) for s in missing):
        raise ValueError("invalid missing-file inventory")
    def production(s):
        p = PurePosixPath(s).parts
        return len(p) >= 3 and p[0] == "crates" and (p[2] == "src" or p[2] == "build.rs")
    absent = [s for s in missing if production(s) and not check_declaration(root, s)]
    if absent:
        raise ValueError("production Rust files without counters: " + ", ".join(sorted(absent)))
    if not {"first_party_rust", "upstream_derived_kernel"}.issubset(report.get("groups", {})):
        raise ValueError("required groups are missing")
    if "strict_first_party_without_separate_test_modules" not in report:
        raise ValueError("strict first-party counters are missing")


def verify_inventory(report):
    tracked = subprocess.check_output(
        ["git","-C",ROOT,"ls-files","-z","--","crates"], text=True).split("\0")
    expected = {p for p in tracked if p.endswith(".rs")}
    present, missing = set(report["per_file"]), set(report["not_in_export"])
    if present & missing or present | missing != expected or len(missing) != len(report["not_in_export"]):
        raise ValueError("coverage inventory differs from tracked Rust files at the candidate revision")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument("--revision", required=True)
    opt = parser.parse_args()
    report = json.loads(opt.report.read_text())
    verify(report, opt.revision)
    verify_inventory(report)
    # Reuse the independent evaluator; its exact integer comparisons decide the numeric gate.
    checker = Path(__file__).resolve().parents[1] / "verification/quality/check_coverage.py"
    raise SystemExit(subprocess.run(["python3", checker, opt.report], check=False).returncode)


if __name__ == "__main__":
    main()
