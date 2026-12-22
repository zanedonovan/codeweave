#!/usr/bin/env python3
"""Replay complete pinned local watch, concurrency, storage test groups against native processes."""
import argparse,hashlib,importlib.util,json,re,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).parent.resolve()
LANE=HERE.parent/"portable_bodies/run.py"
spec=importlib.util.spec_from_file_location('watch_core_lane',LANE)
lane=importlib.util.module_from_spec(spec);spec.loader.exec_module(lane)
GROUPS={
 "watcher":{"FileWatcher SpannerCG integration":3},
 "watch-policy":{"watchDisabledReason":7,"FileWatcher honors the watch policy":1},
 "concurrent-locking":{"issue #238 — connection PRAGMAs (#1)":3,"issue #238 — WAL lets a reader proceed during a writer":1},
 "node-sqlite-backend":{"node:sqlite backend — real index + queries":5},
}
EXTRA=HERE.parent/"portable_bodies/adapter.mjs"
ALIASES=("../src/sync/watch-policy","../src/sync/watcher","../src/mcp/tools","../src/index","../src/db","../src")
BACKEND_DIFFERENCE="node:sqlite backend — real index + queries uses the node:sqlite backend"
def selector(up,inputs):
    data={n+".test.ts":{"source":raw.decode(),"groups":GROUPS[n]} for n,raw in inputs.items()}
    ks=json.loads(subprocess.check_output(["node",HERE/"sites.cjs",up],input=json.dumps(data).encode(),timeout=30))
    keys={(v["file"],v["title"]):v for v in ks}
    if len(ks)!=20 or len(keys)!=len(ks):raise ValueError("unexpected upstream scope")
    return keys
def run(up,cli,probe):
    files=lane.pinned_tests(up,lane.PIN,tuple(GROUPS)); manifest=selector(up,files)
    pat="^(?:"+"|".join(re.escape(g) for v in GROUPS.values() for g in v)+") "
    opts=dict(pattern=pat,expected_count=20,adapter_path=HERE/"adapter.mjs",alias_names=ALIASES,
              require_assertions=True,allow_watch=True,support_modules={"cli-core.mjs":EXTRA})
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);f=base/"codeweave";p=base/"storage-probe";shutil.copy2(cli,f);shutil.copy2(probe,p)
        shutil.copy2(HERE/"supervise.py",base/"supervise.py")
        a=lane.lane(base,up,f,False,files,**opts);b=lane.lane(base,up,f,True,files,**opts)
        if set(a)!=set(manifest) or set(b)!=set(manifest) or files!=lane.pinned_tests(up,lane.PIN,tuple(GROUPS)):
            raise ValueError("upstream changed, test skipped, or mismatched body")
        return {"upstream":lane.PIN,"binary_sha256":lane.digest(f),"probe_sha256":lane.digest(p),"describes":GROUPS,
                "reference_passed":sum(x["status"]=="passed" for x in a.values()),
                "native_passed":sum(x["status"]=="passed" for x in b.values()),"total":len(a),
                "inputs_sha256":{n:hashlib.sha256(v).hexdigest() for n,v in files.items()},
                "support_sha256":{str(x.relative_to(HERE.parent)):lane.digest(x) for x in
                    [EXTRA,LANE,HERE/"adapter.mjs",HERE/"sites.cjs",HERE/"supervise.py",Path(__file__).resolve()]},
                "cases":[{**manifest[k],"reference":a[k],"rust":b[k]} for k in sorted(manifest)]}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--upstream",type=Path,required=True)
    p.add_argument("--cli",type=Path,required=True);p.add_argument("--probe",type=Path,required=True)
    p.add_argument("--out",type=Path,required=True);p.add_argument("--strict",action="store_true");a=p.parse_args()
    r=run(a.upstream.resolve(),a.cli.resolve(),a.probe.resolve());a.out.write_text(json.dumps(r,ensure_ascii=False,indent=2)+"\n")
    print("original",r["reference_passed"],"native",r["native_passed"],"of",r["total"])
    for c in r["cases"]:
        if c["reference"]["status"]!="passed" or c["rust"]["status"]!="passed":print(c["title"],c["reference"],c["rust"])
    if r["reference_passed"]!=20:raise SystemExit("reference not green")
    if a.strict and r["native_passed"]!=20:raise SystemExit("literal mismatches")
if __name__=="__main__":main()
