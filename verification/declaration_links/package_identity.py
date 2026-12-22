#!/usr/bin/env python3
"""Source-linked CLI gates for a Kotlin import collision and an unchanged Cargo integration test."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT / "verification/quality"))
from framework_matrix import PIN, read

PROJECT = "f8a0bbff584dd5c055d02b44dff6852efa7d3f27"
PACKAGE_TEST = "crates/core/tests/graph_store.rs"
PACKAGE_DEF = "crates/core/src/store.rs"


def command(args, env):
    return subprocess.run(args, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          check=True, timeout=120).stdout


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def kotlin(base, upstream, binary, env):
    fix = ROOT / "verification/quality/original_fixtures.cjs"
    inputs = json.loads(command(["node", fix, upstream, "--framework-integration"], env))
    row, = [x for x in inputs if x["test"] == "disambiguates a class-name collision across packages"]
    files = row["files"]
    project = base / "kotlin"
    project.mkdir()
    vendored = ROOT / "crates/indexer/tests/fixtures/kotlin_collision"
    expected_files = {p.name:p.read_text() for p in vendored.iterdir()}
    assert files == expected_files
    for name, source in files.items():
        (project / name).write_text(source)
    db = base / "kotlin.sqlite"
    cli=[binary,"--db",db,"--repo","sample"]
    published = json.loads(command(cli+["index",project,"--store-source"],env))
    command(["node",upstream/"dist/bin/codegraph.js","index",project,"--quiet"],env)
    def bindings(archive, port):
        graph=read(archive,port)[0]
        return {(s[0],s[2],kind,t[0],t[2]) for s,kind,t in graph if s[0]!=t[0]}
    expected=set()
    for consumer,fun,definition in [("CallerA.kt","a","AlphaBar.kt"),("CallerB.kt","b","BetaBar.kt")]:
        expected.update([(consumer,"app","imports",definition,"Bar"),(consumer,fun,"instantiates",definition,"Bar"),
                         (consumer,fun,"calls",definition,"who")])
    actual=bindings(db,True)
    original=bindings(project/".spannercg/spannercg.db",False)
    assert actual==expected and len(expected)==6, (actual-expected,expected-actual)
    # This is adjudication, not a reference rewrite: require the actual original's two contrary outputs.
    wrong={("CallerB.kt","b","instantiates","AlphaBar.kt","Bar"),("CallerB.kt","b","calls","AlphaBar.kt","who")}
    assert original-expected==wrong and len(original & expected)==4,original
    assert published["parseRecoveryFiles"]==2
    with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as conn:
        assert dict(conn.execute("SELECT path,source FROM file WHERE repo='sample'"))==files
    return {"scope":"The four exact upstream files, not a general Kotlin or classpath score.",
            "project_file_sha256":{n:digest(vendored/n) for n in files},"partial_files":published["parseRecoveryPaths"],
            "required_source_pairs":sorted(expected), "matched":len(expected & actual),
            "port_only_vs_source":sorted(actual-expected), "reference_only_vs_source":sorted(original-expected),
            "literal_reference_overlap":len(original&actual)}


def cargo(base, source, binary, env):
    # The public strict probe archives precisely this subtree, preserving its directory prefixes;
    # copy the Git objects, never read unstaged edits or run a target's build scripts.
    tree=command(["git","-C",source,"ls-tree","-rz",PROJECT,"--","crates/core"],env)
    corpus=base/"rust"
    corpus.mkdir()
    manifest={}
    for entry in tree.split(b"\0"):
        if not entry:
            continue
        meta, name=entry.decode().split("\t",1)
        mode,otype,oid=meta.split()
        assert mode in ("100644","100755") and otype=="blob" and name.startswith("crates/core/")
        to=corpus/name
        assert corpus in to.resolve().parents
        to.parent.mkdir(parents=True,exist_ok=True)
        to.write_bytes(command(["git","-C",source,"cat-file","blob",oid],env))
        manifest[name]=digest(to)
    assert "use cg_core::{Edge, GraphFile, Node, Reference, Snapshot, Store};" == (corpus/PACKAGE_TEST).read_text().splitlines()[0]
    assert "pub use store::Store;" in (corpus/"crates/core/src/lib.rs").read_text()
    assert "pub struct Store" in (corpus/PACKAGE_DEF).read_text()
    db=base/"cargo.sqlite"
    cli=[binary,"--db",db,"--repo","sample"]
    published=json.loads(command(cli+["index",corpus],env))
    report=json.loads(command(cli+["affected",PACKAGE_DEF,"--filter","**/tests/*.rs"],env))
    assert not report["truncated"] and PACKAGE_TEST in report["affectedTests"],report
    with sqlite3.connect(db.resolve().as_uri()+"?mode=ro",uri=True) as conn:
        found=conn.execute("""SELECT DISTINCT s.path,t.path,t.name,e.kind,e.line
            FROM edge e JOIN node s ON e.repo=s.repo AND e.src=s.id
            JOIN node t ON t.repo=e.repo AND e.dst=t.id
            WHERE e.repo='sample' AND s.path=? AND t.path=? AND t.name='Store' AND e.kind='imports'
            ORDER BY e.line""",(PACKAGE_TEST,PACKAGE_DEF)).fetchall()
    assert found==[(PACKAGE_TEST,PACKAGE_DEF,"Store","imports",1)],found
    return {"input_commit":PROJECT,"git_subtree":"crates/core","git_files":len(manifest),
            "path_and_sha256_manifest_digest":hashlib.sha256(json.dumps(manifest,sort_keys=True,separators=(",",":")).encode()).hexdigest(),
            "indexed_files":published["files"],"source_linked_import":found,"affected_tests":report["affectedTests"],
            "scope":"Actual grouped use, real public re-export and user-facing reverse file impact; not a claim that every Rust import or test dependency is resolved."}


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for key in ["binary","upstream","source","output"]:
        parser.add_argument("--"+key,type=Path,required=True)
    opt=parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        base=Path(work)
        home=base/"home"
        home.mkdir()
        binpath=base/"codeweave"
        shutil.copy2(opt.binary.resolve(),binpath)
        env=dict(os.environ, HOME=str(home),XDG_CONFIG_HOME=str(home),SPANNERCG_KERNEL="0",
                 SPANNERCG_NO_DAEMON="1",SPANNERCG_WORKERS="1")
        upstream=opt.upstream.resolve()
        assert command(["git","-C",upstream,"rev-parse","HEAD"],env).decode().strip()==PIN
        out={"upstream":PIN,"binary_sha256":digest(binpath),
             "kotlin":kotlin(base,upstream,binpath,env),"cargo":cargo(base,opt.source.resolve(),binpath,env)}
    opt.output.write_text(json.dumps(out,indent=2)+"\n")

if __name__=="__main__":
    main()
