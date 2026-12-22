#!/usr/bin/env python3
"""Verify the independently inspectable list against actual read-only DBs."""
import argparse
import json
import sqlite3
from collections import Counter
from pathlib import Path


def calls(path, port, repo):
    """Same natural identity as verification/compare_graphs.py."""
    with sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True) as db:
        if port:
            ns = db.execute("SELECT id,path,kind,name,start_line,end_line FROM node WHERE repo=?", (repo,))
            caller = db.execute("SELECT src,dst,line FROM edge WHERE repo=? AND kind='calls'", (repo,))
        else:
            ns = db.execute("SELECT id,file_path,kind,name,start_line,end_line FROM nodes")
            caller = db.execute("SELECT source,target,line FROM edges WHERE kind='calls'")
        nodes = {key: tuple(value) for key, *value in ns}
        return {(nodes[a], nodes[b], line or 0) for a,b,line in caller}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream_db", type=Path)
    parser.add_argument("rust_db", type=Path)
    parser.add_argument("--repo", default="corpus")
    parser.add_argument("--baseline", action="store_true", help="require exactly the historical set, not just pinned upstream")
    args = parser.parse_args()
    triage = json.loads(Path(__file__).with_name("call-triage.json").read_text())
    up = calls(args.upstream_db, False, args.repo)
    rs = calls(args.rust_db, True, args.repo)
    labeled = {(tuple(row["from"]), tuple(row["to"]), row["line"]): row for row in triage["sites"]}
    if len(labeled) != len(triage["sites"]) or set(labeled) - up:
        raise SystemExit("triage duplicates or upstream mismatch")
    if args.baseline and set(labeled) != up-rs:
        raise SystemExit("not the historical baseline; rerun without --baseline to review changes")
    print(json.dumps({
        "upstream_calls":len(up), "rust_calls":len(rs), "both":len(up&rs),
        "upstream_only":len(up-rs),"rust_only":len(rs-up),"triaged":len(labeled),
        "verdicts":Counter(row["verdict"] for row in labeled.values()),
        "recovered_since_baseline":Counter(labeled[k]["verdict"] for k in labeled.keys() & rs),
        "new_missing_since_baseline":len((up-rs)-labeled.keys()),
    },indent=2))


if __name__ == "__main__":
    main()
