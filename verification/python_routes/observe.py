#!/usr/bin/env python3
"""Compare exact natural routes and cross-file edges on two pinned upstream fixtures."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile

PIN = "0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
EXPECTED_ROUTES = {
    "creates a route->view edge from urls.py to view class": 1,
    "resolves stacked routes across @login_required to a view named after a builtin (index)": 2,
}


def pairs(db, rust):
    with sqlite3.connect(db.resolve().as_uri() + "?mode=ro", uri=True) as conn:
        node, path, edge, ends = (("node", "path", "edge", "src,dst") if rust
                                  else ("nodes", "file_path", "edges", "source,target"))
        nodes = {row[0]: row[1:] for row in conn.execute(
            f"SELECT id,{path},kind,name,start_line,end_line FROM {node}")}
        all_edges = {(nodes[s], k, nodes[t]) for s, t, k in conn.execute(
            f"SELECT {ends},kind FROM {edge}")}
    return {
        "routes": sorted(e for e in all_edges if e[0][1] == "route" and e[1] in {"references", "imports"}),
        "cross_file": sorted(e for e in all_edges if e[0][0] != e[2][0]),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    up, binary = args.upstream.resolve(), args.binary.resolve()
    assert subprocess.check_output(["git", "-C", up, "rev-parse", "HEAD"], text=True).strip() == PIN
    helper = Path(__file__).resolve().parents[1] / "quality/original_fixtures.cjs"
    inputs = json.loads(subprocess.check_output(["node", helper, up, "--framework-integration"]))
    data = {"upstreamRevision": PIN, "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
            "scope": "Two literal upstream tests. Exact distinct edges by natural path/kind/name/declaration lines on both endpoints and edge kind; route and cross-file subsets overlap. An empty set is not positive coverage. No runtime registration or general parity claim.", "cases": []}
    for entry in inputs:
        key = entry["test"]
        if key not in EXPECTED_ROUTES:
            continue
        with tempfile.TemporaryDirectory() as work:
            w = Path(work)
            project, home = w / "project", w / "home"
            project.mkdir()
            home.mkdir()
            env = dict(os.environ, HOME=str(home), XDG_CONFIG_HOME=str(home),
                       SPANNERCG_NO_DAEMON="1", SPANNERCG_KERNEL="0", SPANNERCG_WORKERS="1")
            files = entry["files"]
            for name, source in files.items():
                dest = project / name
                dest.parent.mkdir(exist_ok=True, parents=True)
                dest.write_text(source)
            db = w / "rust.sqlite"
            subprocess.run([binary, "--db", db, "--repo", "r", "index", project], env=env, capture_output=True, check=True)
            subprocess.run(["node", up / "dist/bin/codegraph.js", "index", project, "--quiet"], env=env, capture_output=True, check=True)
            actual, original = pairs(db, True), pairs(project / ".spannercg/spannercg.db", False)
            assert len(original["routes"]) == EXPECTED_ROUTES[key]
            if key.startswith("creates a route"):
                assert len(original["cross_file"]) == 3
            data["cases"].append({"test": key, "files": {k: hashlib.sha256(v.encode()).hexdigest() for k, v in files.items()},
                                  "original": original, "rust": actual, "equal": actual == original})
    args.output.write_text(json.dumps(data, indent=2) + "\n")
    assert len(data["cases"]) == 2 and all(r["equal"] for r in data["cases"])


if __name__ == "__main__":
    main()
