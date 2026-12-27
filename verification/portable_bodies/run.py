#!/usr/bin/env python3
"""Run the same fourteen original Vitest bodies twice; isolate both homes and freeze the Rust executable."""
import argparse
import hashlib
import json
import os
import re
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


def pinned_tests(upstream, revision, files=FILES):
    def git(*args):
        return subprocess.check_output(["git", "-C", upstream, *args])
    if git("rev-parse","HEAD").decode().strip() != revision:
        raise ValueError("unexpected upstream revision")
    if git("status","--porcelain","--untracked-files=no"):
        raise ValueError("reference checkout has tracked modifications")
    if git("ls-files","--others","--exclude-standard","--","src","__tests__"):
        raise ValueError("reference source tree has untracked inputs")
    return {f: git("cat-file","blob",f"{revision}:__tests__/{f}.test.ts") for f in files}


def suite_file(suite, files, suite_root=None):
    if suite_root is None:
        return Path(suite["name"]).name
    if not suite_root.is_absolute() or ".." in suite_root.parts:
        raise ValueError("invalid exact suite root")
    if any(not re.fullmatch(r"[a-zA-Z0-9_-]+(?:/[a-zA-Z0-9_-]+)*",f) for f in files):
        raise ValueError("invalid exact suite selection")
    allowed={str(suite_root/(f+".test.ts")):f+".test.ts" for f in files}
    if suite["name"] not in allowed:
        raise ValueError("wrong exact reporter suite path")
    return allowed[suite["name"]]


def checked_cases(result, code, stderr, base, expected_count=14, files=FILES, *, suite_root=None):
    cases = {}
    seen = set()
    for suite in result["testResults"]:
        file = suite_file(suite,files,suite_root)
        if file in seen: raise ValueError(f"duplicate suite: {file}")
        seen.add(file)
        if suite.get("message") or suite.get("errors"):
            raise ValueError(f"suite/worker failure: {file}")
        suite_failed = False
        for item in suite["assertionResults"]:
            status = item["status"]
            if status in ("pending","skipped","todo"): continue
            if status not in ("passed","failed"): raise ValueError(f"unexpected test status: {status}")
            suite_failed |= status == "failed"
            key = (file,item["fullName"])
            if key in cases: raise ValueError(f"duplicate {key}")
            cases[key] = {"status":status}
            if status == "failed":
                messages = item.get("failureMessages")
                if not messages: raise ValueError("missing assertion failure")
                if any(marker in m for m in messages for marker in
                       ("UNSUPPORTED_PORTABLE_ADAPTER_OPERATION","BROKEN_PORTABLE_ADAPTER_TRANSPORT")):
                    raise ValueError(f"unavailable native transport operation for {key}")
                line = next((s.strip() for s in messages[0].splitlines() if s.strip()), "unknown")
                cases[key]["failure"] = line.replace(str(base),"$TMP")[:360]
                if file in {"resolution.test.ts","sync.test.ts"}:
                    # Preserve the first original test frame, not the first matching
                    # text in an assertion message. Line-specific adjudication fails
                    # closed if Vitest cannot attribute the failure to its source.
                    frames=re.findall(rf"^\s*at [^\n]*?[/\\]__tests__[/\\]{re.escape(file)}:(\d+):(\d+)\)?\s*$",messages[0],re.M)
                    if frames:
                        cases[key]["first_source_frame"]={"file":file,"line":int(frames[0][0]),"column":int(frames[0][1])}
                    cases[key]["failure_count"]=len(messages)
        if suite.get("status") != ("failed" if suite_failed else "passed"):
            raise ValueError(f"suite and assertion results disagree: {file}")
    if len(cases) != expected_count or seen != {f"{f}.test.ts" for f in files}:
        raise ValueError(f"incorrect test/suite selection: {len(cases)} cases, {seen}")
    failed = sum(c["status"] == "failed" for c in cases.values())
    if (result.get("success") is not (failed == 0) or code != (1 if failed else 0)
            or result.get("numFailedTests") != failed or result.get("numPassedTests") != len(cases)-failed):
        raise ValueError("Vitest exit, global status, or counter disagrees with assertions")
    if (any(result.get(k) for k in ("errors","unhandledErrors","numRuntimeErrorTestSuites")) or
            any(t in stderr.lower() for t in ("unhandled errors", "unhandled rejection", "uncaught exception"))):
        raise ValueError("unhandled failure outside test assertions")
    return cases


def lane(base, upstream, exe, port, pinned, *, pattern=PATTERN, expected_count=14,
         adapter_path=HERE/"adapter.mjs", support_modules=None, require_assertions=False, allow_watch=False,
         alias_names=("../src/extraction/grammars","../src/project-config","../src/extraction","../src/index","../src"),
         vitest_runner=None, deny_source_fallback=False):
    root=base/("native" if port else "reference")
    tests=root/"__tests__";tests.mkdir(parents=True)
    (root/"node_modules").symlink_to(upstream/"node_modules")
    if not (port and deny_source_fallback):(root/"src").symlink_to(upstream/"src")
    for x, body in pinned.items():
        (tests/f"{x}.test.ts").write_bytes(body)
    adapter=root/"adapter.mjs"
    if port:
        shutil.copyfile(adapter_path,adapter)
        for name, source in (support_modules or {}).items():
            if Path(name).name != name: raise ValueError("invalid test-support module name")
            shutil.copyfile(source,root/name)
    bodies=[str((tests/f"{x}.test.ts").relative_to(root)) for x in pinned]
    # Source-level aliases apply only for the port lane and only to selected graph/discovery APIs.
    aliases=[{"find":x,"replacement":str(adapter)} for x in alias_names] if port else []
    setup=[]
    if require_assertions:
        (root/"assertions.mjs").write_text("import {beforeEach,expect} from 'vitest';beforeEach(()=>{expect.hasAssertions()});")
        setup=["./assertions.mjs"]
    (root/"vitest.config.mjs").write_text("export default "+json.dumps({"resolve":{"alias":aliases},
        "test":{"include":bodies,"setupFiles":setup,"testTimeout":45000,"hookTimeout":90000,"cache":False,
                "maxWorkers":1,"minWorkers":1,"fileParallelism":False}}))
    home=root/"home";home.mkdir();temp=root/"temp";temp.mkdir()
    gitconfig=home/".gitconfig";gitconfig.write_text('[user]\n name=fixture\n email=fixture@localhost\n')
    env=dict(os.environ, HOME=str(home),TMPDIR=str(temp), XDG_CONFIG_HOME=str(home),
             XDG_CACHE_HOME=str(home/"cache"), VITE_USER_NODE_ENV="test", GIT_CONFIG_GLOBAL=str(gitconfig),
             GIT_CONFIG_NOSYSTEM="1",CODEWEAVE_BODY_BINARY=str(exe),SPANNERCG_KERNEL="0",
             SPANNERCG_NO_DAEMON="1",SPANNERCG_NO_WATCH="0" if allow_watch else "1",SPANNERCG_WORKERS="1",
             NO_COLOR="1")
    out=root/"result.json"
    run_vitest = subprocess.run if vitest_runner is None else vitest_runner
    r=run_vitest(["node",upstream/"node_modules/vitest/vitest.mjs","run","--root",root,
                      "--config",root/"vitest.config.mjs","--reporter=json","--outputFile",out,
                      "--testNamePattern",pattern,*bodies],env=env,cwd=root,capture_output=True,timeout=240)
    if not out.exists():raise RuntimeError(r.stderr.decode()[-1500:])
    return checked_cases(json.loads(out.read_text()),r.returncode,
                         (r.stderr + r.stdout).decode(errors="replace"),base,expected_count,tuple(pinned))


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--upstream",type=Path,required=True);p.add_argument("--binary",type=Path,required=True)
    p.add_argument("--out",type=Path,required=True);p.add_argument("--strict",action="store_true")
    a=p.parse_args();up=a.upstream.resolve()
    pinned=pinned_tests(up,PIN)
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);exe=base/"codeweave";shutil.copy2(a.binary.resolve(),exe)
        expected=lane(base,up,exe,False,pinned,require_assertions=True);actual=lane(base,up,exe,True,pinned,require_assertions=True)
        if pinned_tests(up,PIN)!=pinned:raise ValueError("reference input changed during run")
        if expected.keys()!=actual.keys():raise ValueError("lane selections disagree")
        report={"upstream":PIN,"binary_sha256":digest(exe),"port_adapter_sha256":digest(HERE/"adapter.mjs"),
                "original_test_sha256":{x:hashlib.sha256(v).hexdigest() for x,v in pinned.items()},
                "scope":"Byte-identical original Vitest files and expectations, selected describes only. Reference uses original TypeScript APIs. Port bridges scanDirectory/getFiles to real index/files CLI and the two extension SQL getters to TEMP read-only schema views on native persisted facts. New CLI process per scan (not a config-cache equivalence proof). No Android runtime or cloud backend tested.",
                "cases":[{"file":"__tests__/"+f,"test":name,"reference":expected[(f,name)],"rust":actual[(f,name)]} for f,name in sorted(expected)]}
        a.out.write_text(json.dumps(report,indent=2,ensure_ascii=False)+"\n")
        for r in report["cases"]:print(r["reference"]["status"],r["rust"]["status"],r["test"][-110:])
        if not all(c["status"]=="passed" for c in expected.values()):raise SystemExit("reference not green")
        if a.strict and not all(c["status"]=="passed" for c in actual.values()):raise SystemExit("native body failures")


if __name__=="__main__":main()
