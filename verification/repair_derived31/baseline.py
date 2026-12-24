"""Actual unchanged-sync defect on the frozen .73 CLI and disposable DB only."""
from pathlib import Path
import argparse
import collections
import hashlib
import json
import os
import sqlite3
import subprocess
import tempfile

SOURCES = {
    "api.ts": "export function target(): number { return 7; }\n",
    "entry.ts": "import { target } from './api';\nexport function run(): number {\n  const a = target();\n  const b = target();\n  const c = target();\n  const d = target();\n  const e = target();\n  return a + b + c + d + e;\n}\n",
    "decoy.ts": "export function target(): number { return 9; }\n",
}
REPO = "repair-target"
PEER = "repair-peer"


def digest(path):
    with path.open("rb") as handle:
        return hashlib.file_digest(handle, "sha256").hexdigest()


def checkout(path):
    path.mkdir()
    for name, text in SOURCES.items():
        (path / name).write_text(text)
    return path


def cli_call(cli, db, repo, home, *args, check=True):
    env = {k: v for k, v in os.environ.items() if k not in ("SPANNERCG_DB", "SPANNERCG_REPO")}
    env.update(HOME=str(home), LLVM_PROFILE_FILE="/dev/null")
    result = subprocess.run([cli, "--db", db, "--repo", repo, "--json", *args],
                            env=env, text=True, capture_output=True, timeout=30)
    if check:
        assert result.returncode == 0, (args[0], result.stderr)
        return json.loads(result.stdout)
    return result


def connect(db):
    return sqlite3.connect(db.as_uri() + "?mode=rw", uri=True, timeout=3)


def calls(c, repo):
    return c.execute("""SELECT e.src,e.dst,e.line,e.col,e.provenance,source.path,target.path
      FROM edge e JOIN node source ON source.repo=e.repo AND source.id=e.src
      JOIN node target ON target.repo=e.repo AND target.id=e.dst
      WHERE e.repo=? AND e.kind='calls' AND source.name='run'
      ORDER BY e.line,e.col,e.dst,e.provenance""", (repo,)).fetchall()


def rows_for_peer(c):
    # Compare exact typed peer rows, including source-retained file facts and FTS names.
    result = {}
    for table in ("repo", "file", "node", "edge", "ref", "raw_cache", "provenance",
                  "derivation_evidence", "publication_scan", "virtual_site", "contract_site",
                  "redux_dispatch_site", "direct_call_site", "event_bus_site", "qualified_call_publication", "text_map"):
        key = "id" if table == "repo" else "repo"
        rows = c.execute(f"SELECT * FROM {table} WHERE {key}=?", (PEER,)).fetchall()
        result[table] = sorted(rows, key=repr)
    result["names"] = c.execute("SELECT names.rowid,names.name,names.qname,names.path,names.segments FROM names JOIN node ON node.sid=names.rowid WHERE node.repo=? ORDER BY names.rowid", (PEER,)).fetchall()
    return result


def damage(c, repo, expected):
    assert len(expected) == 5
    c.execute("PRAGMA foreign_keys=OFF")  # fixture fault, never production
    row = expected[0]
    changed = c.execute("DELETE FROM edge WHERE repo=? AND src=? AND dst=? AND line=? AND col=? AND kind='calls' AND provenance=?",
                        (repo, row[0], row[1], row[2], row[3], row[4])).rowcount
    assert changed == 1
    row = expected[1]
    c.execute("INSERT INTO edge(repo,src,dst,kind,line,col,provenance) VALUES(?,?,?,'calls',?,?,?)",
              (repo, row[0], row[1], row[2], row[3], row[4]))
    c.executemany("INSERT INTO ref(repo,src,kind,line,col,scip) VALUES(?,?,'function_ref',?,?,NULL)",
                  ((repo, f"orphan-p31-{i:05d}", i // 10 + 1, i % 10) for i in range(33000)))
    c.commit()
    assert orphan_refs(c, repo) == 33000
    damaged = calls(c, repo)
    assert len(damaged) == 5 and len(set(damaged)) == 4 and damaged != expected
    return damaged


def orphan_refs(c, repo):
    return c.execute("SELECT count(*) FROM ref r WHERE r.repo=? AND NOT EXISTS(SELECT 1 FROM node n WHERE n.repo=r.repo AND n.id=r.src)", (repo,)).fetchone()[0]


def measure(cli):
    with tempfile.TemporaryDirectory(prefix="cw-repair31-baseline-") as name:
        base = Path(name).resolve(strict=True)
        home = base / "home"; home.mkdir()
        root = checkout(base / "checkout"); peer = checkout(base / "peer")
        db = base / "graph.sqlite"
        initial = cli_call(cli, db, REPO, home, "index", root)
        second = cli_call(cli, db, PEER, home, "index", peer, "--store-source")
        assert initial["published"] and second["published"] and initial["extracted"] == 3
        revision = initial["revision"]
        with connect(db) as c:
            evidence = json.loads(c.execute("SELECT data FROM derivation_evidence WHERE repo=?", (REPO,)).fetchone()[0])
            assert evidence["version"].endswith(".73") and set(evidence["units"]) == set(SOURCES)
            assert c.execute("SELECT count(*) FROM file WHERE repo=? AND source IS NOT NULL", (REPO,)).fetchone()[0] == 0
            assert c.execute("SELECT count(*) FROM publication_scan WHERE repo=? AND revision=?", (REPO, revision)).fetchone()[0] == 1
            before = calls(c, REPO)
            assert len(before) == len(set(before)) == 5 and [r[2] for r in before] == [3,4,5,6,7]
            assert all(r[-2:] == ("entry.ts", "api.ts") for r in before)
            peer_before = rows_for_peer(c)
            assert {r[0] for r in calls(c, PEER)} == {r[0] for r in before}
            bad = damage(c, REPO, before)
        unchanged = cli_call(cli, db, REPO, home, "sync", root)
        assert unchanged["revision"] == revision and unchanged["published"] is False
        with connect(db) as c:
            assert calls(c, REPO) == bad
            assert orphan_refs(c, REPO) == 33000
            assert rows_for_peer(c) == peer_before
        return {"product":"623ae8730a2dcb84f1ddbc54493f38e5df6bd28b",
                "cli_sha256":digest(cli), "driver_sha256":digest(Path(__file__)),
                "source_sha256":{n:hashlib.sha256(v.encode()).hexdigest() for n,v in SOURCES.items()},
                "revision":revision,"initial_published":True,"initial_extracted":initial["extracted"],
                "initial_call_sites":[r[2] for r in before],"damaged_call_sites":[r[2] for r in bad],
                "actual_orphan_refs_before_and_after":33000,"unchanged_sync_published":unchanged["published"],
                "unchanged_sync_reused":unchanged["reused"],"same_revision_after_sync":True,
                "peer_exact_unchanged":True,"ordinary_profile":True,"source_retention":False,
                "scope":"Actual prior CLI and fixture-only SQLite fault; no source or archive outside disposable roots modified. Same-revision unchanged native sync leaves existing derived SQL damage. No raw upstream body parity credit."}


def main():
    p=argparse.ArgumentParser();p.add_argument("--cli",type=Path,required=True);p.add_argument("--manifest",type=Path,required=True);p.add_argument("--out",type=Path,required=True);a=p.parse_args()
    cli=a.cli.resolve(strict=True);m=json.loads(a.manifest.read_text());assert m["product_commit"]=="623ae8730a2dcb84f1ddbc54493f38e5df6bd28b" and digest(cli)==m["binary_sha256"]
    result=measure(cli)
    with a.out.open("x") as f:json.dump(result,f,indent=2);f.write("\n")
    print("actual prior unchanged publication retained five listed/four distinct projected sites and 33000 orphan refs; peer unchanged")

if __name__ == "__main__":
    main()
