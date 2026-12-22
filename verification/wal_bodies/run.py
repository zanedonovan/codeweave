#!/usr/bin/env python3
"""Replay nine unchanged WAL bodies with real committed data, independent writers, and real SIGKILLs."""
import argparse,hashlib,importlib.util,json,os,re,shutil,tempfile,subprocess
from pathlib import Path
HERE=Path(__file__).parent.resolve()
VERIFY=HERE.parent
LANE=VERIFY/"portable_bodies/run.py"
spec=importlib.util.spec_from_file_location('wal_native_lane',LANE)
lane=importlib.util.module_from_spec(spec);spec.loader.exec_module(lane)
GROUPS={"wal-deferral":["DatabaseConnection WAL helpers","checkpointWalTruncate (§7a.1 file containment)"],
        "wal-heal":["WAL heal after killed sessions (#1431)"]}
SUPPORT={"storage.mjs":VERIFY/"watch_storage/adapter.mjs","cli-core.mjs":VERIFY/"portable_bodies/adapter.mjs"}
SUPERVISE=VERIFY/"watch_storage/supervise.py"
SELECT=VERIFY/"extended_bodies/select.cjs"
def run(up,probe):
    if os.environ.get("SPANNERCG_WAL_HEAL_MB") not in (None,"","64"):raise ValueError("use default 64 MiB threshold for this fixed-size pinned fixture")
    pinned=lane.pinned_tests(up,lane.PIN,tuple(GROUPS))
    data={n+".test.ts":{"source":raw.decode(),"groups":GROUPS[n]} for n,raw in pinned.items()}
    manifest=json.loads(subprocess.check_output(["node",SELECT,up],input=json.dumps(data).encode(),timeout=30))
    keys={(v["file"],v["title"]):v for v in manifest}
    if len(keys)!=len(manifest) or len(keys)!=9:raise ValueError("incorrect selected scope")
    pat="^(?:"+"|".join(re.escape(g) for v in GROUPS.values() for g in v)+") "
    opts=dict(pattern=pat,expected_count=9,adapter_path=HERE/"adapter.mjs",require_assertions=True,support_modules=SUPPORT,
        alias_names=("../src/db/index","../src/db/wal-valve","../src/mcp/index","../src/index","../src/db"))
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);f=base/"storage-probe";shutil.copy2(probe,f);shutil.copy2(SUPERVISE,base/"supervise.py")
        a=lane.lane(base,up,f,False,pinned,**opts);b=lane.lane(base,up,f,True,pinned,**opts)
        if set(a)!=set(keys) or set(b)!=set(keys) or pinned!=lane.pinned_tests(up,lane.PIN,tuple(GROUPS)):
            raise ValueError("pinned cases changed or tests skipped")
        return {"upstream":lane.PIN,"probe_sha256":lane.digest(f),"describes":GROUPS,
                "reference_passed":sum(x["status"]=="passed" for x in a.values()),
                "native_passed":sum(x["status"]=="passed" for x in b.values()),"total":len(a),
                "inputs_sha256":{n:hashlib.sha256(v).hexdigest() for n,v in pinned.items()},
                "support_sha256":{str(x.relative_to(VERIFY)):lane.digest(x) for x in
                    [LANE,*SUPPORT.values(),SUPERVISE,SELECT,HERE/"adapter.mjs",Path(__file__).resolve()]},
                "cases":[{**keys[k],"reference":a[k],"rust":b[k]} for k in sorted(keys)]}
if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--upstream",type=Path,required=True)
    p.add_argument("--probe",type=Path,required=True);p.add_argument("--out",type=Path,required=True);p.add_argument("--strict",action="store_true");a=p.parse_args()
    r=run(a.upstream.resolve(),a.probe.resolve());a.out.write_text(json.dumps(r,ensure_ascii=False,indent=2)+"\n")
    print("original",r["reference_passed"],"native",r["native_passed"],"of",r["total"])
    for c in r["cases"]:
        if c["reference"]["status"]!="passed" or c["rust"]["status"]!="passed":print(c["title"],c["reference"],c["rust"])
    if r["reference_passed"]!=9 or (a.strict and r["native_passed"]!=9):raise SystemExit(1)
