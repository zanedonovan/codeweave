#!/usr/bin/env python3
"""Replay all 6 local SQLite edge identity bodies, without adopting a coarser native metadata policy."""
import argparse,hashlib,importlib.util,json,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).parent.resolve()
VERIFY=HERE.parent
LANE=VERIFY/"portable_bodies/run.py"
spec=importlib.util.spec_from_file_location('edge_native_lane',LANE)
lane=importlib.util.module_from_spec(spec);spec.loader.exec_module(lane)
GROUP="edge identity uniqueness (#1034)"
SUPPORT={"storage.mjs":VERIFY/"watch_storage/adapter.mjs","cli-core.mjs":VERIFY/"portable_bodies/adapter.mjs"}
SUPERVISE=VERIFY/"watch_storage/supervise.py"
SELECT=VERIFY/"extended_bodies/select.cjs"
def run(up,probe):
    files=lane.pinned_tests(up,lane.PIN,("db-perf",))
    data={"db-perf.test.ts":{"source":files["db-perf"].decode(),"groups":[GROUP]}}
    manifest=json.loads(subprocess.check_output(["node",SELECT,up],input=json.dumps(data).encode(),timeout=30));keys={(v["file"],v["title"]):v for v in manifest}
    if len(keys)!=6 or len(keys)!=len(manifest):raise ValueError("wrong source scope")
    opts=dict(pattern=r"^edge identity uniqueness \(#1034\) ",expected_count=6,adapter_path=HERE/"adapter.mjs",require_assertions=True,support_modules=SUPPORT,alias_names=("../src/db/queries","../src/db/migrations","../src/db"))
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);f=base/"storage-probe";shutil.copy2(probe,f);shutil.copy2(SUPERVISE,base/"supervise.py")
        a=lane.lane(base,up,f,False,files,**opts);b=lane.lane(base,up,f,True,files,**opts)
        if set(a)!=set(keys) or set(b)!=set(keys) or files!=lane.pinned_tests(up,lane.PIN,tuple(files)):raise ValueError("pinned cases changed/omitted")
        return {"upstream":lane.PIN,"probe_sha256":lane.digest(f),"describes":{"db-perf":[GROUP]},
            "source_sha256":hashlib.sha256(files["db-perf"]).hexdigest(),"reference_passed":sum(x["status"]=="passed" for x in a.values()),
            "native_passed":sum(x["status"]=="passed" for x in b.values()),"total":len(a),
            "support_sha256":{str(x.relative_to(VERIFY)):lane.digest(x) for x in [LANE,*SUPPORT.values(),SUPERVISE,SELECT,HERE/"adapter.mjs",Path(__file__).resolve()]},
            "cases":[{**keys[k],"reference":a[k],"rust":b[k]} for k in sorted(keys)]}
if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--upstream",type=Path,required=True);p.add_argument("--probe",type=Path,required=True);p.add_argument("--out",type=Path,required=True);p.add_argument("--strict",action="store_true");a=p.parse_args()
    r=run(a.upstream.resolve(),a.probe.resolve());a.out.write_text(json.dumps(r,ensure_ascii=False,indent=2)+"\n")
    print("original",r["reference_passed"],"native",r["native_passed"],"of",r["total"])
    for c in r["cases"]:
        if c["reference"]["status"]!="passed" or c["rust"]["status"]!="passed":print(c["title"],c["reference"],c["rust"])
    if r["reference_passed"]!=6 or (a.strict and r["native_passed"]!=6):raise SystemExit(1)
