#!/usr/bin/env python3
"""Compare the first original GoFrame integration fixture through BOTH real CLIs."""
import argparse
import json
import os
import re
import sqlite3
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory


PIN = "0be8aa41994daa80a3f2262bed4c6ff12dc4494b"


def prepare(upstream, dest):
    text = (upstream / "__tests__/goframe.test.ts").read_text()
    # Read the original template string bodies (do not execute the TS test).
    for m in re.finditer(r"fs\.writeFileSync\(\s*path\.join\(dir, ((?:'[^']+'(?:, )?)+)\),\s*`((?:\\.|[^`])*)`\s*\);", text, re.S):
        segments = re.findall(r"'([^']+)'", m[1])
        if segments not in (["api","system","dept.go"],["internal","controller","dept.go"]):
            continue
        path = dest.joinpath(*segments)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(m[2].replace("\\`", "`"))
    assert (dest/"internal/controller/dept.go").is_file() and (dest/"api/system/dept.go").is_file()
    (dest/"go.mod").write_text("module example.com/app\n\nrequire github.com/gogf/gf/v2 v2.7.0\n")


def outcomes(path, rust):
    with sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True) as db:
        if rust:
            nodes = []
            for (file,) in db.execute("SELECT data FROM file WHERE repo='goframe'"):
                obj = json.loads(file)
                nodes.extend(obj["nodes"])
            edges=[]
            for (file,) in db.execute("SELECT data FROM file WHERE repo='goframe'"):
                edges.extend(json.loads(file)["edges"])
            names={n["id"]:n for n in nodes}
            routes=sorted(n["name"] for n in nodes if n["kind"]=="route")
            pairs=sorted([names[e["source"]]["name"],names[e["target"]]["name"]]
                         for e in edges if (e.get("metadata") or {}).get("synthesizedBy")=="goframe-route")
        else:
            routes = [r[0] for r in db.execute("SELECT name FROM nodes WHERE kind='route' ORDER BY name")]
            pairs = [list(r) for r in db.execute("SELECT src.name,dst.name FROM edges e JOIN nodes src ON e.source=src.id JOIN nodes dst ON e.target=dst.id WHERE json_extract(e.metadata,'$.synthesizedBy')='goframe-route' ORDER BY src.name,dst.name")]
        return {"routes":routes,"calls":pairs}


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream",type=Path, help="pinned built upstream with dist/bin/codegraph.js and its tests")
    parser.add_argument("binary",type=Path)
    args=parser.parse_args()
    with TemporaryDirectory() as work:
        root=Path(work); base=args.upstream.resolve()
        if subprocess.check_output(["git","-C",str(base),"rev-parse","HEAD"],text=True).strip()!=PIN:
            raise SystemExit("Expected pinned upstream "+PIN)
        left,right=root/"up",root/"rust"; left.mkdir();right.mkdir()
        prepare(base,left);prepare(base,right)
        env=dict(os.environ,HOME=work,XDG_CONFIG_HOME=work,SPANNERCG_NO_DAEMON="1",SPANNERCG_KERNEL="0",SPANNERCG_WORKERS="2")
        subprocess.run(["node",str(base/"dist/bin/codegraph.js"),"index",str(left),"--quiet"],env=env,stdout=subprocess.DEVNULL,check=True)
        subprocess.run([str(args.binary.resolve()),"--db",str(root/"port.sqlite"),"--repo","goframe","index",str(right)],stdout=subprocess.DEVNULL,check=True)
        upstream=outcomes(left/".spannercg/spannercg.db",False);port=outcomes(root/"port.sqlite",True)
        print(json.dumps({"upstreamRevision":PIN,"pinnedOriginalFixture":"__tests__/goframe.test.ts (first case)","upstream":upstream,"rust":port,"exact":upstream==port},indent=2))
        if upstream!=port or len(port["calls"])!=2 or len(port["routes"])!=3:raise SystemExit(1)


if __name__=="__main__":main()
