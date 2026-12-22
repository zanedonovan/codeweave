#!/usr/bin/env python3
"""Measure all three remaining original sync groups against both actual public implementations."""
import argparse,hashlib,json,re,shutil,subprocess,sys,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
PORT=HERE.parent/"portable_bodies";SELECT=HERE.parent/"extended_bodies"/"select.cjs"
sys.path.insert(0,str(PORT))
from run import PIN,lane,pinned_tests,digest
GROUPS={"sync":["Sync Module Sync resolves refs satisfied by a new export in another file (#1240)","Sync Module Sync rebinds or parks refs when a resolved symbol is removed (#1240 removal case)","Scoped sync parity (#watcher-scoped)"]}
def selection(up,pinned):
    args={n+".test.ts":{"source":raw.decode(),"groups":GROUPS[n]} for n,raw in pinned.items()}
    manifest=json.loads(subprocess.check_output(["node",SELECT,up],input=json.dumps(args).encode()))
    selected={(r["file"],r["title"]):r for r in manifest}
    if len(selected)!=12 or len(manifest)!=len(selected) or sum(f=="sync.test.ts" for f,_ in selected)!=12:raise ValueError("unexpected source suite selection")
    return selected
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for key in ["upstream","binary","out"]:p.add_argument("--"+key,type=Path,required=True)
    p.add_argument("--strict",action="store_true");a=p.parse_args()
    up=a.upstream.resolve();pinned=pinned_tests(up,PIN,tuple(GROUPS));selected=selection(up,pinned)
    proc="^(?:"+"|".join(re.escape(g) for gs in GROUPS.values() for g in gs)+") "
    opts=dict(pattern=proc,expected_count=12,adapter_path=HERE/"adapter.mjs",alias_names=("../src/project-config","../src/extraction","../src/index"),require_assertions=True)
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);exe=base/"subject";shutil.copy2(a.binary.resolve(),exe);h=digest(exe)
        reference=lane(base,up,exe,False,pinned,**opts);native=lane(base,up,exe,True,pinned,**opts)
        if pinned_tests(up,PIN,tuple(GROUPS))!=pinned or reference.keys()!=selected.keys() or native.keys()!=selected.keys() or digest(exe)!=h:raise ValueError("changed input or substituted/missing test")
    count=lambda rows: sum(r["status"]=="passed" for r in rows.values())
    def phase(r):return {**r,"phase":"assertions_passed" if r["status"]=="passed" else ("beforeEach_missing_ESM_binding" if r.get("first_source_frame",{}).get("line")==580 else "test_failed_inspect_message")}
    cases=[{**selected[k],"reference":phase(reference[k]),"rust":phase(native[k])} for k in sorted(selected)]
    out={"upstream":PIN,"binary_sha256":h,"profile":"remaining-sync","total":len(cases),"reference_passed":count(reference),"native_passed":count(native),
         "describes":GROUPS,"inputs_sha256":{n:hashlib.sha256(v).hexdigest() for n,v in pinned.items()},
         "manifest_sha256":hashlib.sha256(json.dumps([selected[k] for k in sorted(selected)],sort_keys=True,separators=(',',':')).encode()).hexdigest(),
         "transport_sha256":{p.parent.name+"/"+p.name:digest(p) for p in (SELECT,PORT/"run.py",HERE/"adapter.mjs",Path(__file__).resolve())},
         "scope":"Actual selected public sync, read-only status, callers and nodes. Original undeclared cross-ES-module identifier beforeEach failures remain literal failures (not passing source predicates).",
         "cases":cases}
    a.out.write_text(json.dumps(out,indent=2,ensure_ascii=False)+"\n")
    for row in cases:
        if row["reference"]["status"]!="passed" or row["rust"]["status"]!="passed":print(row["title"],row["reference"],row["rust"])
    print("original",out["reference_passed"],"native",out["native_passed"],"/",len(cases))
    failed={r["line"]:r["rust"] for r in cases if r["rust"]["status"]!="passed"}
    if out["reference_passed"]!=12 or (a.strict and (set(failed)!={588,603,619} or any(v["failure"]!="AssertionError: expected [] to include 'run'" or v["phase"]!="beforeEach_missing_ESM_binding" or v["failure_count"]!=1 for v in failed.values()))):raise SystemExit(1)
if __name__=="__main__":main()
