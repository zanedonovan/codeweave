#!/usr/bin/env python3
"""Fail the requested 100% line and branch gate, without rounding away missed outcomes."""
import argparse
import json
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    opt = parser.parse_args()
    report = json.loads(opt.report.read_text())
    groups = report["groups"]
    # Count the original-derived kernel, not just the adapter or best-covered crate.
    required = [
        ("first-party Rust", groups["first_party_rust"]),
        ("Rust kernel derived from the reference", groups["upstream_derived_kernel"]),
    ]
    if "strict_first_party_without_separate_test_modules" in report:
        required.append(("first-party without separate test modules",
                         report["strict_first_party_without_separate_test_modules"]))
    failed = False
    for name, group in required:
        for unit in ("lines", "branches"):
            covered, total = group[unit]["hit"], group[unit]["total"]
            if not (0 <= covered <= total and total > 0):
                raise ValueError(f"{name} has no valid {unit} denominator")
            passed = covered == total
            print(f"{'PASS' if passed else 'FAIL'} {name}: {unit} {covered}/{total}; "
                  f"{total - covered} uncovered")
            failed |= not passed
    print("Instrumentable Rust only. This gate alone establishes neither parity nor release readiness.")
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
