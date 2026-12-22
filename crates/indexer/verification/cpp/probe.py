#!/usr/bin/env python3
"""Compare typed C++/Objective-C endpoints on both real indexing CLIs."""
import argparse
import hashlib
import json
import os
import shutil
import sqlite3
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
QUALITY = HERE.parents[3] / "verification/quality"
PIN = "0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
CPP = {
    "resolves callers through typed object pointers",
    "resolves typed pointer callers when the method name is ambiguous and the call sits inside a return/declaration",
    "bridges a base virtual method to the subclass override",
}


def fixtures(upstream):
    def run(script, *args):
        return json.loads(subprocess.check_output(["node", script, upstream, *args]))

    cases = [c for c in run(QUALITY / "original_fixtures.cjs", "--framework-integration")
             if c["test"] in CPP]
    assert len(cases) == len(CPP) and {c["test"] for c in cases} == CPP
    cases.append(run(HERE / "objc-fixture.cjs"))
    return cases


def endpoints(db, rust):
    with sqlite3.connect(db.resolve().as_uri() + "?mode=ro", uri=True) as conn:
        if rust:
            files = [json.loads(v) for (v,) in conn.execute("select data from file")]
            nodes = {n["id"]: (f["path"], n["kind"], n["qualifiedName"], n["startLine"], n["endLine"])
                     for f in files for n in f["nodes"]}
            edges = ((e["source"], e["kind"], e["target"]) for f in files for e in f["edges"])
        else:
            nodes = {row[0]: row[1:] for row in conn.execute(
                "select id,file_path,kind,qualified_name,start_line,end_line from nodes")}
            edges = conn.execute("select source,kind,target from edges")
        return {(nodes[s], k, nodes[t]) for s, k, t in edges if s in nodes and t in nodes
                and (k in ("imports", "calls") or k == "references" and nodes[s][0] != nodes[t][0])}


def compare_case(w, i, case, upstream, exe):
    root, home, db = w / str(i), w / f"home{i}", w / f"db{i}.sqlite"
    root.mkdir()
    home.mkdir()
    for path, source in case["files"].items():
        assert Path(path).name == path, path
        (root / path).write_text(source, encoding="utf-8")
    env = dict(os.environ, HOME=str(home), XDG_CONFIG_HOME=str(home),
               SPANNERCG_KERNEL="0", SPANNERCG_NO_DAEMON="1", SPANNERCG_WORKERS="1")
    for cmd in ([exe, "--db", db, "--repo", "r", "index", root],
                ["node", upstream / "dist/bin/codegraph.js", "index", root, "--quiet"]):
        subprocess.run(cmd, check=True, capture_output=True, env=env, timeout=60)
    original = endpoints(root / ".spannercg/spannercg.db", False)
    candidate = endpoints(db, True)
    return {
        "test": case["test"],
        "inputs": {f: hashlib.sha256(s.encode()).hexdigest() for f, s in case["files"].items()},
        "matched": sorted(original & candidate),
        "missing": sorted(original - candidate),
        "portOnly": sorted(candidate - original),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    upstream = args.upstream.resolve()
    rev = subprocess.check_output(["git", "-C", upstream, "rev-parse", "HEAD"], text=True).strip()
    assert rev == PIN
    with tempfile.TemporaryDirectory() as work:
        w = Path(work)
        exe = w / "codeweave"
        shutil.copy2(args.binary.resolve(), exe)
        cases = [compare_case(w, i, c, upstream, exe) for i, c in enumerate(fixtures(upstream))]
        report = {"originalRevision": PIN, "binarySha256": hashlib.sha256(exe.read_bytes()).hexdigest(),
                  "scope": "All calls/imports and cross-file references in three statically hydrated original C++ tests plus one pure Objective-C test, keyed by complete qualified/file/kind/line-range identities. Not runtime dispatch proof or whole-program parity. No fixture execution.",
                  "cases": cases}
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print([(r["test"], len(r["matched"]), len(r["missing"]), len(r["portOnly"])) for r in cases])


if __name__ == "__main__":
    main()
