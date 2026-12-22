"""Join phase-10 local behavior to *distinct original declarations*, not just runtimes.

The full-name scope is fixed independently of observed pass/fail results. The same
parameterized installer declaration can run twice; an assertionless original run
is visible, never credited. Runtime-specific evidence is preserved per declaration.
"""
from collections import Counter
import hashlib
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
VERIFY = HERE.parent
PIN = "0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
GROUPS = {
    "cpp": {
        "extraction": ["Import Extraction " + group for group in (
            "C++ namespace qualifiedName prefixing", "C++ forward declarations do not mint phantom class nodes (#1093)",
            "C++ reference-return method/function names (#1093 follow-up)", "C++ user-defined conversion operator names (#1093 follow-up)",
            "C++ explicit operator-call refs (#1247)", "C/C++ imports")],
        "cpp-preparse-defusal": ["openPureVirtualBodies (pure-virtual declarations get method nodes)",
                                  "defuseDeclArgMacroCalls (declaration-argument macro statements)"]},
    "sync": {
        "sync": ["Sync Module " + group for group in ("Sync Functionality", "Git-based sync",
                "Incremental sync honors the ignore matcher (#766)", "Cross-file module-attribute caller edges survive callee re-index (#899)")],
        "multi-repo-workspace": ["multi-repo workspaces (#514) + .gitignore-respect default (#970, #976)"]},
    "storage": {
        "watcher": {"FileWatcher SpannerCG integration": 3},
        "watch-policy": {"watchDisabledReason": 7, "FileWatcher honors the watch policy": 1},
        "concurrent-locking": {"issue #238 — connection PRAGMAs (#1)": 3, "issue #238 — WAL lets a reader proceed during a writer": 1},
        "node-sqlite-backend": {"node:sqlite backend — real index + queries": 5}},
    "query": {"search-query-parser":["parseQuery","boundedEditDistance"],
              "explore-output-budget":["normalizeQuerySpelling (Erlang mod:fn/arity)"]},
}
SIZE = {"cpp":38,"sync":47,"storage":20,"query":26,"install":28}
SUBJECT = {"cpp":("binary_sha256","extraction_probe_sha256"),"sync":("binary_sha256","binary_sha256"),
           "storage":("binary_sha256","binary_sha256"),"query":("probe_binary_sha256","query_probe_sha256"),
           "install":("binary_sha256","binary_sha256")}
def check(condition, message):
    if not condition: raise ValueError(message)
def sha(value):
    return hashlib.sha256(value).hexdigest()
def test_bytes(up, name):
    return subprocess.check_output(["git","-C",up,"show",PIN+":__tests__/"+name+".test.ts"])
def selection(profile,up,include_renderer=False):
    if profile == "install":
        src=test_bytes(up,"installer-targets")
        # These are 28 fixed runtime rows at 23 source declarations. Includes a
        # conditional early-return that expect.hasAssertions exposes.
        before="Installer targets — "
        expected={}
        def add(group,lines):
            for i in lines:
                line=src.decode().splitlines()[i-1].strip()
                check(line.startswith("it('") and "'," in line, "installer source declaration changed")
                title=before+group+" "+line[4:line.index("',")]
                expected["installer-targets.test.ts",title]={"file":"installer-targets.test.ts","title":title,"line":i}
        for target in ("codex","antigravity"):
            add("contract "+target+" location=global",(107,121,129,161,169))
        add("registry",(1270,1282,1289))
        add("partial-state idempotency",(203,219,512,524,542,557,573,598,613,635,651,676,684,865,887))
        check(len(expected)==SIZE[profile] and len({c["line"] for c in expected.values()})==23,"installer scope")
        return expected,{"installer-targets":sha(src)}
    groups=dict(GROUPS[profile])
    if profile=="query" and include_renderer:
        groups["explore-output-budget"]=[*groups["explore-output-budget"],"getExploreOutputBudget","spannercg_explore output respects the adaptive budget"]
    sources={k:test_bytes(up,k) for k in groups}
    data={n+".test.ts":{"source":raw.decode(),"groups":groups[n]} for n,raw in sources.items()}
    select=VERIFY/("watch_storage/sites.cjs" if profile=="storage" else "extended_bodies/select.cjs")
    sites=json.loads(subprocess.check_output(["node",select,up],input=json.dumps(data).encode(),timeout=30))
    expected={(c["file"],c["title"]):c for c in sites}
    check(len(expected)==len(sites)==SIZE[profile]+(17 if include_renderer else 0),"incomplete pinned local scope "+profile)
    return expected,{k:sha(raw) for k,raw in sources.items()}

def dispositions(case):
    ref,port=case["reference"],case.get("rust",case.get("port"))
    check(isinstance(ref,dict) and isinstance(port,dict),"missing measured original/native result")
    for result in (ref,port):
        check(result["status"] in ("passed","failed"),"unmeasured local case")
        check(result["status"]!="failed" or result.get("failure"),"unattributed failure")
    if ref["status"]!="passed":
        check("assertion" in ref["failure"].lower() and "none" in ref["failure"].lower(),"unexpected original test failure")
        return "original_no_assertion",None
    return "paired",port["status"]

def attach(profile,files,report,expected,reference_only=None):
    counts=Counter();seen=set();only_seen=set()
    for c in report["cases"]:
        key=(c.get("file","installer-targets.test.ts"),c.get("title",c.get("test")))
        if profile=="query" and c.get("rust") is None:
            check(key not in expected and key in reference_only and key not in only_seen and c["reference"]["status"]=="passed", "substituted reference-only query outcome")
            x=reference_only[key];check(c["line"]==x["line"] and c["expect_sites"]==x["expect_sites"], "wrong original-only site")
            only_seen.add(key)
            counts["reference_only"]+=1
            continue
        check(key in expected and key not in seen,"missing, substituted or repeated local body")
        x=expected[key];seen.add(key)
        check(x["line"]==c["line"] and (profile=="install" or x["expect_sites"]==c.get("expect_sites")),
              "wrong original declaration or assertion sites")
        matches=[row for row in files["__tests__/"+key[0]]["cases"] if row["line"]==x["line"] and key[1].endswith(" "+row["title"])]
        check(len(matches)==1,"source declaration not unique")
        kind,status=dispositions(c)
        if kind=="original_no_assertion":
            check(profile=="install" and key[1]=="Installer targets — contract codex location=global install preserves a pre-existing sibling MCP server (where applicable)", "unqualified original assertionless body")
        counts[kind]+=1
        if status: counts[status]+=1
        row=matches[0]
        if kind=="paired":
            row.setdefault("evidence",{}).setdefault("unchanged_local_"+profile,[]).append({
                "runtime":key[1],"reference":"passed","port":status,
                **({"failure":c.get("rust",c.get("port"))["failure"]} if status=="failed" else {})})
        else:
            row.setdefault("original_nonasserting_runs",[]).append(key[1])
    check(seen==set(expected),"undeclared omission from selected local cases")
    check(profile!="query" or (counts["reference_only"]==17 and only_seen==set(reference_only)),"incomplete reference-only presentation scope")
    return counts

def bind_transport(profile,report):
    lane="portable_bodies/run.py";select="extended_bodies/select.cjs"
    if profile=="install":
        pairs={"runner_sha256":"installer_bodies/run.py","vitest_lane_sha256":lane,"adapter_sha256":"installer_bodies/adapter.mjs"}
        check(all(report.get(k)==sha((VERIFY/v).read_bytes()) for k,v in pairs.items()),"installer runner mismatch")
        return [VERIFY/v for v in pairs.values()]
    audited={
        "cpp":("adapters_sha256",["cpp_boundaries/run.py",lane,select,"extended_bodies/extract-adapter.mjs","extraction_bodies/adapter.mjs"]),
        "sync":("transport_sha256",[select,lane,"sync_workspace/adapter.mjs","sync_workspace/run.py"]),
        "storage":("support_sha256",[lane,"portable_bodies/adapter.mjs","watch_storage/adapter.mjs","watch_storage/sites.cjs","watch_storage/supervise.py","watch_storage/run.py"]),
        "query":("source_sha256",["verification/query_explore/adapter.mjs","verification/query_explore/original_bodies.py","verification/"+lane,"verification/"+select,"crates/core/src/query_syntax.rs","crates/core/examples/query_syntax.rs"]),
    }
    field,paths=audited[profile];root=VERIFY.parent if profile=="query" else VERIFY
    check(report.get(field)=={rel:sha((root/rel).read_bytes()) for rel in paths},"local runner, observer or adapter differs")
    if profile not in ("query","install"):
        check(report["describes"]==GROUPS[profile], "local group scope differs")
    return [root/rel for rel in paths]

def join(reports,files,up,manifest):
    recorded={};pathnames=[]
    for profile in SIZE:
        path=reports/("local-"+profile+".json")
        if not path.is_file(): continue
        report=json.loads(path.read_text())
        origin_key,manifest_key=SUBJECT[profile]
        check(report["upstream"]==PIN and report[origin_key]==manifest[manifest_key],"local body candidate mismatch")
        if profile=="storage":check(report["probe_sha256"]==manifest["storage_probe_sha256"],"wrong native connection observer")
        expected,source_hashes=selection(profile,up)
        if profile=="install":
            actual={"installer-targets":report["source_sha256"]}
        else:
            actual=report[{"cpp":"source_sha256","sync":"inputs_sha256","storage":"inputs_sha256","query":"original_test_sha256"}[profile]]
        check(actual==source_hashes,"local original bytes differ")
        pathnames.extend(bind_transport(profile,report))
        if profile=="sync":
            payload=json.dumps([expected[k] for k in sorted(expected)],sort_keys=True,separators=(",",":")).encode()
            check(report["manifest_sha256"]==sha(payload),"workspace declaration digest differs")
        other=({k:v for k,v in selection("query",up,True)[0].items() if k not in expected} if profile=="query" else {})
        counts=attach(profile,files,report,expected,other)
        if profile in ("cpp","sync","storage","query"):
            check((report["total"],report["reference_passed"],report["native_passed"])==(len(expected),counts["paired"],counts["passed"]),"contradictory local outcome totals")
        elif profile=="install":
            check((report["selected"],report["original_asserted"],report["candidate_asserted"])==(len(expected),counts["paired"],sum(c["port"]["status"]=="passed" for c in report["cases"])),"installer totals differ")
        recorded[profile]=dict(counts)
        pathnames.append(path)
    return recorded,pathnames
