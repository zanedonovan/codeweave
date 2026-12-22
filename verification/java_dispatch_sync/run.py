#!/usr/bin/env python3
"""Replay the complete original interface dispatch lifecycle group on both implementations."""
import argparse,hashlib,json,re,subprocess,sys,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
PORT=HERE.parent/"portable_bodies";SELECT=HERE.parent/"extended_bodies"/"select.cjs"
sys.path.insert(0,str(PORT))
from run import PIN,lane,pinned_tests,digest
NAME="sync-bridge-resynthesis"
GROUP="sync bridge re-synthesis"
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for key in ["upstream","binary","out"]:p.add_argument("--"+key,type=Path,required=True)
    p.add_argument("--strict",action="store_true");a=p.parse_args()
    up=a.upstream.resolve();pinned=pinned_tests(up,PIN,(NAME,))
    manifest=json.loads(subprocess.check_output(["node",SELECT,up],input=json.dumps({NAME+".test.ts":{"source":pinned[NAME].decode(),"groups":[GROUP]}}).encode()))
    selected={(r["file"],r["title"]):r for r in manifest}
    if len(selected)!=3 or len(manifest)!=len(selected) or sorted(r["line"] for r in manifest)!=[120,137,158]:raise ValueError("unexpected source suite")
    opts=dict(pattern="^"+re.escape(GROUP)+" ",expected_count=3,adapter_path=HERE/"adapter.mjs",alias_names=("../src/extraction/grammars","../src",),require_assertions=True)
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);exe=a.binary.resolve();h=digest(exe)
        reference=lane(base,up,exe,False,pinned,**opts);native=lane(base,up,exe,True,pinned,**opts)
        if pinned_tests(up,PIN,(NAME,))!=pinned or reference.keys()!=selected.keys() or native.keys()!=selected.keys() or digest(exe)!=h:raise ValueError("changed input or substituted/missing test")
    count=lambda rows: sum(r["status"]=="passed" for r in rows.values())
    cases=[{**selected[k],"reference":reference[k],"rust":native[k]} for k in sorted(selected)]
    out={"upstream":PIN,"binary_sha256":h,"profile":"java-dispatch-full-sync","total":len(cases),"reference_passed":count(reference),"native_passed":count(native),
         "describes":[GROUP],"inputs_sha256":{n:hashlib.sha256(v).hexdigest() for n,v in pinned.items()},
         "manifest_sha256":hashlib.sha256(json.dumps([selected[k] for k in sorted(selected)],sort_keys=True,separators=(',',':')).encode()).hexdigest(),
         "transport_sha256":{p.parent.name+"/"+p.name:digest(p) for p in (SELECT,PORT/"run.py",HERE/"adapter.mjs",Path(__file__).resolve())},
         "scope":"Actual complete unchanged group; CLI index/full sync and repo-local read-only SQLite columns, checking every persisted node/edge projection against fresh; original does not test runtime dispatch.",
         "cases":cases}
    a.out.write_text(json.dumps(out,indent=2,ensure_ascii=False)+"\n")
    for row in cases: print(row["title"],row["reference"]["status"],row["rust"]["status"])
    if out["reference_passed"]!=3 or (a.strict and out["native_passed"]!=3):raise SystemExit(1)
if __name__=="__main__":main()
