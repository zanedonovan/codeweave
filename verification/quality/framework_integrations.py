#!/usr/bin/env python3
"""Compare graphs on independently hydrated, literal reference integration fixtures."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

from framework_matrix import HERE, PIN, read


def measure(edges, port):
    loose = lambda e: (e[0][:3], e[1], e[2][:3])
    relaxed = set(map(loose, port))
    return {
        "reference": len(edges),
        "exact": len(edges & port),
        "relaxed": sum(loose(e) in relaxed for e in edges),
        "example_not_found": next(iter(sorted(e for e in edges if loose(e) not in relaxed)), None),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--native-and-app", action="store_true", help="Additional original graph fixtures for mobile, JS, Drupal and Go Gin")
    parser.add_argument("--output", type=Path, required=True)
    opt = parser.parse_args()
    up, binary = opt.upstream.resolve(), opt.binary.resolve()
    assert subprocess.check_output(["git", "-C", up, "rev-parse", "HEAD"], text=True).strip() == PIN
    inputs = json.loads(subprocess.check_output(
        ["node", HERE / "original_fixtures.cjs", up, "--native-and-app" if opt.native_and_app else "--framework-integration"]))
    cases = []
    for case in inputs:
        with tempfile.TemporaryDirectory() as work:
            w = Path(work)
            fixture = w / "project"
            fixture.mkdir()
            home = w / "home"
            home.mkdir()
            for name, source in case["files"].items():
                dest = fixture / name
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_text(source)
            env = dict(os.environ, HOME=str(home), XDG_CONFIG_HOME=str(home),
                       SPANNERCG_KERNEL="0", SPANNERCG_NO_DAEMON="1", SPANNERCG_WORKERS="1")
            db = w / "port.sqlite"
            row = {"suite": case["suite"], "test": case["test"], "files": {
                k: hashlib.sha256(v.encode()).hexdigest() for k, v in case["files"].items()}}
            cases.append(row)
            for name, cmd in [("port", [binary,"--db",db,"--repo","sample","index",fixture]),
                                ("reference", ["node",up/"dist/bin/codegraph.js","index",fixture,"--quiet"])]:
                try:
                    r = subprocess.run(cmd, capture_output=True, timeout=60, env=env)
                except subprocess.TimeoutExpired:
                    row[name] = "timeout"
                    continue
                row[name] = "indexed" if r.returncode==0 else f"failed ({r.returncode})"
                if r.returncode:
                    row[name+"_error"] = r.stderr.decode(errors="replace").replace(str(w),"$TMP")[-360:]
            if row["reference"] != "indexed":
                continue
            graph, synthesized, _ = read(fixture/".spannercg/spannercg.db", False)
            port = read(db, True)[0] if row["port"] == "indexed" else set()
            cross = {e for e in graph if e[0][0] != e[2][0]}
            outgoing = {e for e in graph if e[0][1] == "route" and e[1] != "contains"}
            labelled = set().union(*synthesized.values())
            row.update(cross_file=measure(cross, port), route_out=measure(outgoing, port),
                       reference_synthesis=measure(labelled, port),
                       port_only_cross_file=len({e for e in port-graph if e[0][0]!=e[2][0]}))
    output = {"reference": PIN, "binary_sha256": hashlib.file_digest(binary.open("rb"),"sha256").hexdigest(),
              "scope": ("Eight additional original test files examined; seven yielded 14 projects. Drupal supplied no statically recoverable stand-alone fixture in this mode. " if opt.native_and_app else "22 of 23 tests in original frameworks-integration.test.ts have directly statically recoverable file writes. Original 23 test assertions are executed separately only under upstream. ") + "Literal writes (including unconditional try bodies and concatenated strings) reconstructed via TS syntax, without evaluating any fixture. For each workload independently measure cross-file pairs, outgoing route pairs and reference-labelled synthesis (overlapping, do not add). Exact = file/kind/name/declaration row range on both endpoints and edge kind; relaxed = omit endpoint ranges. Reference relationships in failed Rust indexes count as missing; no assertions about false positives there. No edge-site/multiplicity, no semantic correctness score, and no equivalence asserted for an empty set.",
              "cases": cases}
    opt.output.write_text(json.dumps(output,indent=2)+"\n")
    for group in ("cross_file","route_out","reference_synthesis"):
        print(group, [sum(r[group][key] for r in cases if group in r) for key in ("exact","relaxed","reference")])
if __name__ == "__main__":
    main()
