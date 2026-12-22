#!/usr/bin/env python3
"""Measure four complete sync groups and the entire workspace suite against both actual public implementations."""
import argparse,hashlib,json,re,shutil,subprocess,sys,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
PORT=HERE.parent/"portable_bodies";SELECT=HERE.parent/"extended_bodies"/"select.cjs"
sys.path.insert(0,str(PORT))
from run import PIN,lane,pinned_tests,digest
GROUPS={"sync":["Sync Module "+x for x in ("Sync Functionality","Git-based sync","Incremental sync honors the ignore matcher (#766)","Cross-file module-attribute caller edges survive callee re-index (#899)")],
        "multi-repo-workspace":["multi-repo workspaces (#514) + .gitignore-respect default (#970, #976)"]}
def selection(up,pinned):
    args={n+".test.ts":{"source":raw.decode(),"groups":GROUPS[n]} for n,raw in pinned.items()}
    manifest=json.loads(subprocess.check_output(["node",SELECT,up],input=json.dumps(args).encode()))
    selected={(r["file"],r["title"]):r for r in manifest}
    if len(selected)!=47 or len(manifest)!=len(selected) or sum(f=="sync.test.ts" for f,_ in selected)!=22:raise ValueError("unexpected source suite selection")
    return selected
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for key in ["upstream","binary","out"]:p.add_argument("--"+key,type=Path,required=True)
    p.add_argument("--strict",action="store_true");a=p.parse_args()
    up=a.upstream.resolve();pinned=pinned_tests(up,PIN,tuple(GROUPS));selected=selection(up,pinned)
    proc="^(?:"+"|".join(re.escape(g) for gs in GROUPS.values() for g in gs)+") "
    opts=dict(pattern=proc,expected_count=47,adapter_path=HERE/"adapter.mjs",alias_names=("../src/project-config","../src/extraction","../src/index"),require_assertions=True)
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);exe=base/"subject";shutil.copy2(a.binary.resolve(),exe);h=digest(exe)
        reference=lane(base,up,exe,False,pinned,**opts);native=lane(base,up,exe,True,pinned,**opts)
        if pinned_tests(up,PIN,tuple(GROUPS))!=pinned or reference.keys()!=selected.keys() or native.keys()!=selected.keys() or digest(exe)!=h:raise ValueError("changed input or substituted/missing test")
    count=lambda rows: sum(r["status"]=="passed" for r in rows.values())
    def phase(r):return {**r,"phase":"assertions_passed" if r["status"]=="passed" else "test_failed_inspect_message"}
    cases=[{**selected[k],"reference":phase(reference[k]),"rust":phase(native[k])} for k in sorted(selected)]
    out={"upstream":PIN,"binary_sha256":h,"profile":"sync-workspace","total":len(cases),"reference_passed":count(reference),"native_passed":count(native),
         "describes":GROUPS,"inputs_sha256":{n:hashlib.sha256(v).hexdigest() for n,v in pinned.items()},
         "manifest_sha256":hashlib.sha256(json.dumps([selected[k] for k in sorted(selected)],sort_keys=True,separators=(',',':')).encode()).hexdigest(),
         "transport_sha256":{p.parent.name+"/"+p.name:digest(p) for p in (SELECT,PORT/"run.py",HERE/"adapter.mjs",Path(__file__).resolve())},
         "not_selected":{"sync.test.ts":{"new_exports":5,"unimported_global_fallback":3,"scoped_updates":4}},
         "scope":"Real local filesystem and actual local Git fixtures; original TS APIs vs Rust public CLI source changes, workspace scope, query, callers, files and publication. Does not verify internal Git algorithm, OS watcher, cloud, handle caching, optional scoped partial updates or every resolver feature.",
         "cases":cases}
    a.out.write_text(json.dumps(out,indent=2,ensure_ascii=False)+"\n")
    for row in cases:
        if row["reference"]["status"]!="passed" or row["rust"]["status"]!="passed":print(row["title"],row["reference"],row["rust"])
    print("original",out["reference_passed"],"native",out["native_passed"],"/",len(cases))
    if out["reference_passed"]!=47 or (a.strict and out["native_passed"]!=47):raise SystemExit(1)
if __name__=="__main__":main()
