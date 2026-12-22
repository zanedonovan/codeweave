#!/usr/bin/env python3
"""Run the same fourteen original Vitest bodies twice; isolate both homes and freeze the Rust executable."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

PIN = "0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
HERE = Path(__file__).resolve().parent
FILES = ("include-config", "exclude-config", "extension-mapping", "android-res-exclusion")
PATTERN = "include behavior — scanDirectory|exclude behavior — scanDirectory|indexAll honors spannercg.json end-to-end|Android resource XML exclusion"


def digest(p):
    with p.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def lane(base, upstream, exe, port):
    root=base/("native" if port else "reference")
    tests=root/"__tests__";tests.mkdir(parents=True)
    (root/"node_modules").symlink_to(upstream/"node_modules")
    (root/"src").symlink_to(upstream/"src")
    for x in FILES:
        shutil.copyfile(upstream/"__tests__"/f"{x}.test.ts",tests/f"{x}.test.ts")
    adapter=root/"adapter.mjs"
    if port:
        shutil.copyfile(HERE/"adapter.mjs",adapter)
    bodies=[str((tests/f"{x}.test.ts").relative_to(root)) for x in FILES]
    # Source-level aliases apply only for the port lane and only to selected graph/discovery APIs.
    aliases=[{"find":x,"replacement":str(adapter)} for x in ("../src/extraction/grammars","../src/project-config","../src/extraction","../src/index","../src")] if port else []
    (root/"vitest.config.mjs").write_text("export default "+json.dumps({"resolve":{"alias":aliases},
        "test":{"include":bodies,"testTimeout":45000,"hookTimeout":90000,"cache":False,
                "maxWorkers":1,"minWorkers":1,"fileParallelism":False}}))
    home=root/"home";home.mkdir();temp=root/"temp";temp.mkdir()
    gitconfig=home/".gitconfig";gitconfig.write_text('[user]\n name=fixture\n email=fixture@localhost\n')
    env=dict(os.environ, HOME=str(home),TMPDIR=str(temp), XDG_CONFIG_HOME=str(home),
             XDG_CACHE_HOME=str(home/"cache"), VITE_USER_NODE_ENV="test", GIT_CONFIG_GLOBAL=str(gitconfig),
             GIT_CONFIG_NOSYSTEM="1",CODEWEAVE_BODY_BINARY=str(exe),SPANNERCG_KERNEL="0",
             SPANNERCG_NO_DAEMON="1",SPANNERCG_NO_WATCH="1",SPANNERCG_WORKERS="1",
             NO_COLOR="1")
    out=root/"result.json"
    r=subprocess.run(["node",upstream/"node_modules/vitest/vitest.mjs","run","--root",root,
                      "--config",root/"vitest.config.mjs","--reporter=json","--outputFile",out,
                      "--testNamePattern",PATTERN,*bodies],env=env,cwd=root,capture_output=True,timeout=240)
    if not out.exists():raise RuntimeError(r.stderr.decode()[-1500:])
    result=json.loads(out.read_text());cases={}
    for suite in result["testResults"]:
        for item in suite["assertionResults"]:
            if item["status"] in ("pending","skipped","todo"): continue
            key=(Path(suite["name"]).name,item["fullName"])
            if key in cases:raise ValueError(f"duplicate {key}")
            cases[key]={"status":item["status"]}
            if item.get("failureMessages"):
                failure=item["failureMessages"][0].split("\n")
                # The leading assertion (never probe output from the host's own directories).
                cases[key]["failure"]=next((s.strip().replace(str(base),"$TMP") for s in failure if s.strip()),"unknown")[:360]
    if len(cases)!=14:
        raise RuntimeError(f"expected exactly 14 executed cases, got {len(cases)}; log={r.stderr.decode()[-900:]}; reports={[(Path(s['name']).name,s.get('message','')[:200]) for s in result['testResults']]}")
    if r.returncode==0 and any(v["status"]!='passed' for v in cases.values()):raise RuntimeError("inconsistent Vitest status")
    return cases


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--upstream",type=Path,required=True);p.add_argument("--binary",type=Path,required=True)
    p.add_argument("--out",type=Path,required=True);p.add_argument("--strict",action="store_true")
    a=p.parse_args();up=a.upstream.resolve()
    if subprocess.check_output(["git","-C",up,"rev-parse","HEAD"],text=True).strip()!=PIN:raise ValueError("unexpected upstream")
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);exe=base/"codeweave";shutil.copy2(a.binary.resolve(),exe)
        expected=lane(base,up,exe,False);actual=lane(base,up,exe,True)
        assert expected.keys()==actual.keys()
        report={"upstream":PIN,"binary_sha256":digest(exe),"port_adapter_sha256":digest(HERE/"adapter.mjs"),
                "original_test_sha256":{x:digest(up/"__tests__"/f"{x}.test.ts") for x in FILES},
                "scope":"Byte-identical original Vitest files and expectations, selected describes only. Reference uses original TypeScript APIs. Port bridges scanDirectory/getFiles to real index/files CLI and the two extension SQL getters to TEMP read-only schema views on native persisted facts. New CLI process per scan (not a config-cache equivalence proof). No Android runtime or cloud backend tested.",
                "cases":[{"file":"__tests__/"+f,"test":name,"reference":expected[(f,name)],"rust":actual[(f,name)]} for f,name in sorted(expected)]}
        a.out.write_text(json.dumps(report,indent=2,ensure_ascii=False)+"\n")
        for r in report["cases"]:print(r["reference"]["status"],r["rust"]["status"],r["test"][-110:])
        if not all(c["status"]=="passed" for c in expected.values()):raise SystemExit("reference not green")
        if a.strict and not all(c["status"]=="passed" for c in actual.values()):raise SystemExit("native body failures")


if __name__=="__main__":main()
