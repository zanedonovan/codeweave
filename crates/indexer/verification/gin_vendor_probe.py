#!/usr/bin/env python3
"""Offline source-only smoke test of the official Gin v1.10.1 Go module plus a small example app."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

from gin_probe import read

SHA = "9dacb88b9d0f4b9e92b24344bcbb4e8646acaaa13182cbad491063e33061d11b"
COMMIT = "b5af7796535d97d9c7af42539af01d787fcb3b4d"
MODULE = "github.com/gin-gonic/gin"
EXAMPLE = """package main

import g "github.com/gin-gonic/gin"

func Auth(c *g.Context) { c.Next() }
func Show(c *g.Context) { c.JSON(200, "ok") }
func main() {
    r := g.New()
    api := r.Group("/v1", Auth)
    api.GET("/users", Show)
}
"""
APP_PATH="examples/codeweave/main.go"


def verify(archive, binary):
    assert hashlib.sha256(archive.read_bytes()).hexdigest()==SHA, "not the pinned official module archive"
    with tempfile.TemporaryDirectory() as work:
        base=Path(work)
        frozen=base/"codeweave"
        shutil.copy2(binary, frozen)
        with frozen.open("rb") as exe:
            digest=hashlib.file_digest(exe,"sha256").hexdigest()
        root=base/"module"
        root.mkdir()
        with zipfile.ZipFile(archive) as z:
            prefix=f"{MODULE}@v1.10.1/"
            for name in z.namelist():
                assert name.startswith(prefix)
                rel=name[len(prefix):]
                if rel=="go.mod" or rel.endswith(".go") and not rel.endswith("_test.go"):
                    target=root/rel
                    assert root in target.resolve().parents
                    target.parent.mkdir(parents=True,exist_ok=True)
                    target.write_bytes(z.read(name))
        app=root/APP_PATH
        assert not app.exists()
        app.parent.mkdir(parents=True,exist_ok=True)
        app.write_text(EXAMPLE)
        db=base/"scope.sqlite"
        def cmd(*args):
            return json.loads(subprocess.check_output([frozen,"--db",db,"--repo","gin",*args],text=True,timeout=60))
        indexed=cmd("index",root)
        actual={n["name"] for n in cmd("callees","Next","--file","context.go")["nodes"]}
        assert {"Auth","Show"} <= actual
        graph,synth,_=read(db,True)
        edges=synth["gin-middleware-chain"]
        targets={(a[0],a[2],b[0],b[2]) for a,relation,b in edges if relation=="calls" and b[0]==APP_PATH}
        expected={("context.go","Next",APP_PATH,"Auth"),("context.go","Next",APP_PATH,"Show")}
        assert targets==expected
        assert any(a[:3]==(APP_PATH,"route","GET /v1/users") and relation=="references" and
                   b[:3]==(APP_PATH,"function","Show") for a,relation,b in graph)
        return {"gin":{"tag":"v1.10.1","commit":COMMIT,"zip_sha256":SHA},"synthetic_application":APP_PATH,
                "binary_sha256":digest,
                "indexed_files":indexed["files"],"indexed_nodes":indexed["nodes"],"parse_recovery_files":indexed["parseRecoveryFiles"],
                "named_candidates":sorted(expected),"terminal_route":"GET /v1/users → Show",
                "scope":"Real module non-test sources plus synthetic app within that module; no Go server, runtime request or traffic executed."}


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--archive",required=True,type=Path)
    p.add_argument("--binary",required=True,type=Path)
    p.add_argument("--output",required=True,type=Path)
    a=p.parse_args()
    a.output.write_text(json.dumps(verify(a.archive.resolve(),a.binary.resolve()),indent=2)+"\n")
