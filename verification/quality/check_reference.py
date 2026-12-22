#!/usr/bin/env python3
"""Check reproducibility of measured upstream relationships; not an agent-quality or semantic-accuracy score."""
import argparse
import collections
import json
from pathlib import Path
import re

PIN = "0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
SETS = {
    "synthesis-all-static.json": (45, ["observed"]),
    "framework-integrations.json": (22, ["cross_file", "route_out", "reference_synthesis"]),
    "native-and-app.json": (14, ["cross_file", "route_out", "reference_synthesis"]),
}


def identity(row):
    # Historical integration snapshot predates the redundant suite field.
    return row.get("suite") or "frameworks-integration.test.ts", row["test"]


def measure(report, baseline, count, groups, binary):
    if (report.get("reference") or report.get("upstream")) != PIN:
        raise ValueError("unrecognized reference revision")
    if report.get("binary_sha256") != binary:
        raise ValueError("graph report is not from this candidate binary")
    as_dict = lambda xs: {identity(i): i for i in xs}
    expected = as_dict(baseline["cases"])
    rows = as_dict(report["cases"])
    if (len(report["cases"]) != count or len(baseline["cases"]) != count
            or len(expected) != count or set(rows) != set(expected)):
        raise ValueError("fixture identity, count or uniqueness mismatch; review a changed baseline")
    totals = collections.defaultdict(lambda: [0, 0])
    incomplete = []
    for key, base in expected.items():
        row = rows[key]
        if not base["files"] or row.get("files") != base["files"]:
            raise ValueError(f"{key}: changed or missing fixture input bytes")
        is_synth = groups == ["observed"]
        port = row.get("rust" if is_synth else "port")
        orig = row.get("upstream" if is_synth else "reference")
        if orig != "indexed":
            raise ValueError(f"{key}: reference graph unavailable; cannot mark as equivalent")
        if port != "indexed":
            incomplete.append(key)
        facts = row["observed"] if is_synth else {k: row[k] for k in groups}
        oracle = base["observed"] if is_synth else {k: base[k] for k in groups}
        if set(facts) != set(oracle):
            raise ValueError(f"{key}: missing or unexpected reference measurement")
        for label, obs in facts.items():
            n = obs["reference"]
            found = obs["found_in_rust"] if is_synth else obs["exact"]
            if (type(n) is not int or type(found) is not int
                    or n != oracle[label]["reference"] or not 0 <= found <= n):
                raise ValueError(f"{key}: invalid reference denominator for {label}")
            if port != "indexed" and found:
                raise ValueError(f"{key}: reported graph results for a failed publication")
            t = totals["reference-tagged" if is_synth else label]
            t[0] += found
            t[1] += n
    return incomplete, dict(totals)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("candidate", type=Path, help="directory with reports and binary manifest")
    parser.add_argument("--baseline", type=Path, default=Path(__file__).parent / "b9ab135",
                        help="frozen expected fixture sets/bytes and reference counts")
    args = parser.parse_args()
    binary = json.loads((args.candidate / "manifest.json").read_text())["binary_sha256"]
    if not re.fullmatch(r"[a-f0-9]{64}", binary):
        raise ValueError("invalid candidate binary digest")
    failed = False
    for name, (count, groups) in SETS.items():
        read = lambda d: json.loads((d / name).read_text())
        gaps, totals = measure(read(args.candidate), read(args.baseline), count, groups, binary)
        print(f"{name}: indexed {count-len(gaps)}/{count}")
        for k, (found, total) in sorted(totals.items()):
            print(f"  {k}: {found}/{total} exact reference pairs")
            failed |= found != total
        failed |= bool(gaps) or not any(t[1] for t in totals.values())
    print("Categories overlap: do not sum them. Conservative abstention may be justified but is not "
          "exact reproduction. Extra port relationships, additional fixtures, scoring and runtime "
          "targets are outside this subset inclusion check.")
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
