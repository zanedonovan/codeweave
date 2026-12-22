#!/usr/bin/env python3
"""Compare the two implementations' source-local Gin-shaped fixture and reindex a counterfactual."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from registry_probe import tagged

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "verification/quality"))
from framework_matrix import PIN, read


def run(cmd, env):
    return subprocess.run(cmd, check=True, env=env, capture_output=True, timeout=60, text=True).stdout


def compare(upstream, binary):
    result = {"upstream": PIN}
    label = "gin-middleware-chain"
    with tempfile.TemporaryDirectory() as work:
        base = Path(work)
        frozen = base / "codeweave"
        shutil.copy2(binary, frozen)
        with frozen.open("rb") as f:
            result["binary_sha256"] = hashlib.file_digest(f, "sha256").hexdigest()
        home = base / "home"
        home.mkdir()
        env = dict(os.environ, HOME=str(home), XDG_CONFIG_HOME=str(home),
                   SPANNERCG_NO_DAEMON="1", SPANNERCG_KERNEL="0", SPANNERCG_WORKERS="1")
        assert run(["git", "-C", upstream, "rev-parse", "HEAD"], env).strip() == PIN
        literal = json.loads(run(["node", ROOT / "verification/quality/original_fixtures.cjs", upstream, "--native-and-app"],env))
        one, = (c for c in literal if c["suite"] == "gin-middleware-chain.test.ts")
        fixture = base / "project"
        shutil.copytree(ROOT / "crates/indexer/tests/gin_fixture", fixture)
        assert one["files"] == {p.name:p.read_text() for p in fixture.iterdir()}
        db = base / "port.db"
        reference = fixture / ".spannercg/spannercg.db"
        cli = [frozen, "--db", db, "--repo", "sample"]
        run(cli + ["index", fixture], env)
        run(["node", upstream / "dist/bin/codegraph.js", "index", fixture, "--quiet"], env)
        a, b = tagged(reference, False, label), tagged(db, True, label)
        a_graph, _, _ = read(reference, False)
        b_graph, _, _ = read(db, True)
        def routes(g):
            return {e for e in g if e[0][1] == "route" and e[1] == "references"}
        def cross(g):
            return {e for e in g if e[0][0] != e[2][0]}
        def counts(x, y):
            return {"reference":len(x), "matching":len(x & y), "port_only":len(y-x)}
        result.update(
            registration_candidates=counts(a,b), route_references=counts(routes(a_graph),routes(b_graph)),
            cross_file_pairs=counts(cross(a_graph),cross(b_graph)),
            evidence=sorted(b), reference_only_cross_file_pairs=sorted(cross(a_graph)-cross(b_graph)),
            scope="Single pinned static fixture, not runtime. GET is empty; Engine.Handlers is not assigned to Context.handlers. Natural source/target, rows, edge kind and registration-site evidence compared."
        )
        assert len(a)==3 and a==b
        assert len(routes(a_graph))==1 and routes(a_graph)==routes(b_graph)
        def targets():
            q = json.loads(run(cli + ["callees", "Next","--file","gin.go"],env))
            return {n["name"] for n in q["nodes"]}
        assert {"Logger","Recovery","getUser"} <= targets()
        core=fixture/"gin.go"
        core.write_text(core.read_text().replace("c.handlers[c.index](c)","_ = c.handlers[c.index]"))
        update=json.loads(run(cli+["sync",fixture], env))
        assert not tagged(db,True,label) and not ({"Logger","Recovery","getUser"} & targets())
        result["warm_update"]={"cache_reused":update["reused"],"stale_gin_candidates":0}
    return result


if __name__ == "__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--upstream",type=Path,required=True)
    p.add_argument("--binary",type=Path,required=True)
    p.add_argument("--output",type=Path,required=True)
    a=p.parse_args()
    a.output.write_text(json.dumps(compare(a.upstream.resolve(),a.binary.resolve()),indent=2)+"\n")
