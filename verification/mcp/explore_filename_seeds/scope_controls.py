#!/usr/bin/env python3
"""Recovered portable Explore scope controls, NOT a surviving raw receipt.

The exact authored fixture and calls ran on main202 (binary SHA256
d4424257477921e2ef332949ffe1b93d5afdb0b3d9d0efcc90888ef887eeca0f) against
the pinned original (SpannerCG 0be8aa41994daa80a3f2262bed4c6ff12dc4494b).
The old computer reset; both raw JSON and binary were lost. Prior actual
observed ordered node path/name projections are reconstructed below, not
fabricated raw responses. This script captures NEW actual responses and checks
historical invariants, not a byte-for-byte before/after claim. A fresh genuine
baseline JSON may optionally be supplied for exact unchanged-JSON comparisons.

Usage:
  python3 scope_controls.py CANDIDATE_BIN \
       UPSTREAM/dist/bin/codegraph.js OUT_JSON
  python3 scope_controls.py BASELINE_BIN \
       UPSTREAM/dist/bin/codegraph.js BASELINE_JSON --capture-only
  python3 scope_controls.py CANDIDATE_BIN \
       UPSTREAM/dist/bin/codegraph.js OUT_JSON --baseline-json BASELINE_JSON

No compilation, project edits, remote access or provider credentials. All
checkout sources are authored synthetic fixtures and all indexes are temporary.
"""
from pathlib import Path
import argparse
import hashlib
import json
import os
import select
import subprocess
import tempfile

MAIN202_SHA = "d4424257477921e2ef332949ffe1b93d5afdb0b3d9d0efcc90888ef887eeca0f"
UPSTREAM_COMMIT = "0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
FIX = {
    "alpha": {
        "src/widget.ts": "export function alphaWidget() { return 'ALPHA_ONLY_FILE'; }\n",
        "src/noise.ts": "export function alphaNoise() { return 'ALPHA_NOISE'; }\n",
        "lib/collision.ts": "export class widget { ts() { return 'ALPHA_COLLISION_METHOD'; } }\n",
        "lib/shortnames.ts": "export function ts() { return 'ALPHA_SHORT_SYMBOL'; }\n",
        "docs/intro.py": "def intro():\n    return 'ALPHA_PY'\n",
    },
    "beta": {
        "src/widget.ts": "export function betaWidget() { return 'BETA_ONLY_FILE'; }\n",
        "src/noise.ts": "export function betaNoise() { return 'BETA_NOISE'; }\n",
        "foreign/solo.ts": "export function onlyBetaExport() { return 'BETA_SOLO'; }\n",
        "lib/collision.ts": "export class widget { ts() { return 'BETA_COLLISION_METHOD'; } }\n",
    },
}
QUERIES = [
    "widget.ts", "src/widget.ts", "widget.ts path:lib", "widget.ts kind:function",
    "widget.ts name:alphaWidget", "widget.ts ts", '"widget.ts"',
    "./src/widget.ts", "foreign/solo.ts",
]
POSITIVES = {
    "alpha:widget.ts", "alpha:src/widget.ts",
    "beta:widget.ts", "beta:foreign/solo.ts",
}

# Transcribed from the actual main202 tool outputs. These are deliberately
# ordered path/name projections only; never pretend to have the old raw JSON.
METHOD = ("lib/collision.ts", "ts")
FILE = ("src/widget.ts", "widget.ts")
FUNC = ("src/widget.ts", "alphaWidget")
CLASS = ("lib/collision.ts", "widget")
SHORT = ("lib/shortnames.ts", "ts")
COLLISION_FILE = ("lib/collision.ts", "collision.ts")
SHORT_FILE = ("lib/shortnames.ts", "shortnames.ts")
NOISE_FILE = ("src/noise.ts", "noise.ts")
NOISE_FUNC = ("src/noise.ts", "alphaNoise")
OLD_BARE = [METHOD, FILE, FUNC, CLASS, SHORT, COLLISION_FILE, SHORT_FILE, NOISE_FILE, NOISE_FUNC]
OLD_FILTER = [METHOD, CLASS, SHORT, COLLISION_FILE, SHORT_FILE]
OLD_SEARCH = [METHOD, FILE, CLASS, FUNC, SHORT, COLLISION_FILE, SHORT_FILE, NOISE_FILE, NOISE_FUNC]
HISTORICAL_UNCHANGED = {
    "alpha:widget.ts path:lib": OLD_FILTER,
    "alpha:widget.ts kind:function": [FUNC, SHORT, NOISE_FUNC],
    "alpha:widget.ts name:alphaWidget": [FUNC],
    "alpha:widget.ts ts": [FUNC, METHOD, SHORT, FILE, CLASS, COLLISION_FILE, SHORT_FILE, NOISE_FILE, NOISE_FUNC],
    'alpha:"widget.ts"': OLD_BARE,
    "alpha:./src/widget.ts": [FUNC, CLASS, METHOD, SHORT, FILE, NOISE_FILE, NOISE_FUNC, COLLISION_FILE, SHORT_FILE],
    "alpha:foreign/solo.ts": [SHORT, METHOD, COLLISION_FILE, SHORT_FILE, NOISE_FILE, FILE, CLASS, NOISE_FUNC, FUNC],
    "alpha:search": OLD_SEARCH,
    "alpha:search-filter": OLD_FILTER,
}


def sha(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def decode(r):
    if r.get("error"):
        return {"rpcError": r["error"]}
    result = r.get("result", {})
    if result.get("isError"):
        return {"toolError": result}
    content = result.get("content", [])
    if content:
        t = content[0].get("text", "")
        try:
            return json.loads(t)
        except json.JSONDecodeError:
            return t
    return result


def rpc(cmd, calls, cwd, env):
    p = subprocess.Popen(
        cmd, cwd=cwd, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        stderr=subprocess.PIPE, bufsize=0,
    )
    def req(method, i=None, **params):
        body = {"jsonrpc": "2.0", "method": method, "params": params}
        if i is not None:
            body["id"] = i
        p.stdin.write((json.dumps(body) + "\n").encode())
        if i is None:
            return
        while select.select([p.stdout], [], [], 40)[0]:
            line = p.stdout.readline()
            if not line:
                raise RuntimeError("RPC closed")
            r = json.loads(line)
            if r.get("id") == i:
                return r
        raise TimeoutError(method)
    try:
        init = req("initialize", 1, protocolVersion="2025-11-25",
                   capabilities={}, clientInfo={"name": "scope-control", "version": "1"})
        assert init.get("result"), init
        req("notifications/initialized")
        return {
            label: decode(req("tools/call", i, name=name, arguments=args))
            for i, (label, name, args) in enumerate(calls, 2)
        }
    finally:
        p.stdin.close()
        p.wait(timeout=10)
        assert p.returncode == 0, p.stderr.read().decode()


def capture(cw, up):
    # This genuinely runs local original and native CLIs; no mocked baseline.
    with tempfile.TemporaryDirectory(prefix="cw-scope-controls-") as tmp:
        root = Path(tmp).resolve()
        env = dict({k:v for k,v in os.environ.items() if not k.startswith("SPANNERCG_")},
                   HOME=str(root/"home"), XDG_CONFIG_HOME=str(root/"home"),
                   SPANNERCG_NO_DAEMON="1", SPANNERCG_KERNEL="0",
                   SPANNERCG_NO_WATCH="1", SPANNERCG_WORKERS="2")
        (root/"home").mkdir()
        db = root/"graph.db"
        def materialize(folder, files):
            for path, body in files.items():
                p = folder/path
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_text(body, encoding="utf-8")
        def run(cmd, cwd=root, ok=True):
            p = subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True, timeout=60)
            assert (p.returncode == 0) == ok, (cmd, p.returncode, p.stderr)
            if not ok:
                return {"exit": p.returncode, "stderr": p.stderr, "stdout": p.stdout}
            try:
                return json.loads(p.stdout)
            except json.JSONDecodeError:
                return p.stdout
        for repo, files in FIX.items():
            materialize(root/repo, files)
            run([str(cw), "--db", str(db), "--repo", repo, "index", "--store-source", str(root/repo)])
        materialize(root/"original", FIX["alpha"])
        run(["node", str(up), "index", "--store-source", str(root/"original")], root/"original")
        base = [str(cw), "--db", str(db)]
        calls = [(f"alpha:{q}", "spannercg_explore", {"repo":"alpha", "query":q}) for q in QUERIES]
        calls.extend([
            ("beta:widget.ts", "spannercg_explore", {"repo":"beta","query":"widget.ts"}),
            ("beta:foreign/solo.ts", "spannercg_explore", {"repo":"beta","query":"foreign/solo.ts"}),
            ("unscoped", "spannercg_explore", {"query":"widget.ts"}),
            ("missing-repo", "spannercg_explore", {"repo":"unknown","query":"widget.ts"}),
            ("alpha:search", "spannercg_search", {"repo":"alpha","query":"widget.ts","limit":20}),
            ("alpha:search-filter", "spannercg_search", {"repo":"alpha","query":"widget.ts path:lib","limit":20}),
        ])
        mcp = rpc(base+["serve","--mcp","--tools","all"],calls,root,env)
        rev = mcp["alpha:widget.ts"]["revision"]
        task = rpc(base+["--repo","alpha","serve","--mcp","--tools","all","--task-context"],[
            ("alpha:task-context","spannercg_task_context",{"atRevision":rev,"query":"widget.ts","includeCode":True}),
            ("alpha:task-context-filter","spannercg_task_context",{"atRevision":rev,"query":"widget.ts path:lib","includeCode":False}),
            ("alpha:task-forbidden-repo","spannercg_task_context",{"atRevision":rev,"repo":"beta","query":"widget.ts"}),
            ("alpha:task-foreign-revision","spannercg_task_context",{"atRevision":mcp["beta:widget.ts"]["revision"],"query":"widget.ts"}),
        ],root,env)
        original = rpc(["node",str(up),"serve","--mcp","--no-watch","--path",str(root/"original")],
                       [(q,"spannercg_explore",{"query":q}) for q in QUERIES],root/"original",env)
        cli = {}
        for q in QUERIES:
            cli["alpha:explore:"+q] = run(base+["--repo","alpha","explore",q,"--json"])
        for repo,q in [("beta","widget.ts"),("beta","foreign/solo.ts")]:
            cli[repo+":explore:"+q] = run(base+["--repo",repo,"explore",q,"--json"])
        for q in ["widget.ts","widget.ts path:lib"]:
            cli["alpha:query:"+q] = run(base+["--repo","alpha","query",q,"--limit","20","--json"])
            cli["alpha:context:"+q] = run(base+["--repo","alpha","context",q,"--json"])
        cli["unscoped"] = run(base+["explore","widget.ts","--json"],ok=False)
        return {
            "fixture":FIX,"nativeSha256":sha(cw),"upstreamSha256":sha(up),
            "upstream_commit":UPSTREAM_COMMIT,
            "nativeMCP":mcp,"nativeTaskMCP":task,"nativeCLI":cli,"upstreamAlphaMCP":original,
        }


def nodes(v):
    return [(n["filePath"],n["name"]) for n in v["nodes"]]


def check(current, before=None):
    a=current["nativeMCP"]
    cli=current["nativeCLI"]
    tasks=current["nativeTaskMCP"]
    checks=[]
    def eq(label,x,y):
        assert x==y, (label,x,y)
        checks.append(label)
    def require(label,condition):
        assert condition,label
        checks.append(label)

    # Real current MCP and CLI responses, no cross-repo result or source leak.
    for k,v in a.items():
        if "nodes" not in v:
            continue
        repo=k.split(":",1)[0]
        require("repo/revision/source scope "+k,
            v["repo"]==repo and set(v["revisions"])=={repo}
            and all(n["repo"]==repo for n in v["nodes"])
            and ("BETA_" if repo=="alpha" else "ALPHA_") not in json.dumps(v))
        ck=k.replace(":",":explore:",1)
        if ck in cli:
            eq("MCP/CLI agreement "+k,v,cli[ck])
    eq("search agreement",a["alpha:search"],cli["alpha:query:widget.ts"])
    eq("filtered search agreement",a["alpha:search-filter"],cli["alpha:query:widget.ts path:lib"])
    eq("task context agreement",tasks["alpha:task-context"],cli["alpha:context:widget.ts"])
    require("unscoped MCP refusal","select a repo explicitly (2 available)" in json.dumps(a["unscoped"]))
    require("unscoped CLI refusal",cli["unscoped"]["exit"]==1 and not cli["unscoped"]["stdout"]
            and "select a repo explicitly (2 available)" in cli["unscoped"]["stderr"])
    require("unknown repo refusal","unknown repository: unknown" in json.dumps(a["missing-repo"]))
    require("task foreign repo refusal",tasks["alpha:task-forbidden-repo"].get("rpcError",{}).get("code")==-32602
            and "repository is selected by the operator" in json.dumps(tasks["alpha:task-forbidden-repo"]))
    require("task foreign revision refusal","expected revision does not match the current published view" in json.dumps(tasks["alpha:task-foreign-revision"]))

    # Actual historical ordered path/name projections for unchanged controls.
    for k,expected in HISTORICAL_UNCHANGED.items():
        eq("historical projection "+k,nodes(a[k]),expected)
    eq("historical task bare projection",nodes(tasks["alpha:task-context"]),OLD_BARE)
    eq("historical task no-code filtered projection",nodes(tasks["alpha:task-context-filter"]),OLD_FILTER)
    eq("historical CLI filtered context projection",nodes(cli["alpha:context:widget.ts path:lib"]),OLD_FILTER)
    require("task no-code filter excludes bodies",tasks["alpha:task-context-filter"]["includeCode"] is False
            and "ALPHA_COLLISION_METHOD" not in json.dumps(tasks["alpha:task-context-filter"]))

    # Real collision: preserve method exact qname and file identity together.
    original=current["upstreamAlphaMCP"]["widget.ts"]
    require("actual original collision/file/short-name bodies",
            isinstance(original,str) and all(x in original for x in
            ["ALPHA_COLLISION_METHOD","ALPHA_ONLY_FILE","ALPHA_SHORT_SYMBOL"]))
    for k in ("alpha:widget.ts","beta:widget.ts"):
        repo=k.split(":",1)[0]
        ns=a[k]["nodes"]
        require("exact collision method "+k,any(n["kind"]=="method"
            and n["qualifiedName"]=="widget::ts" and n["filePath"]=="lib/collision.ts" for n in ns))
        require("exact file "+k,any(n["kind"]=="file"
            and n["name"]=="widget.ts" and n["filePath"]=="src/widget.ts" for n in ns))
        require("actual file function "+k,any(n["kind"]=="function" and n["name"]==repo+"Widget" for n in ns))
        require("extension-only noise excluded "+k,not any(n["filePath"]=="src/noise.ts" for n in ns))
        require("collision and selected file source "+k,all(x in json.dumps(a[k]) for x in
            [repo.upper()+"_COLLISION_METHOD",repo.upper()+"_ONLY_FILE"]))
    require("genuine short symbol and source retained",
            SHORT in nodes(a["alpha:widget.ts"]) and "ALPHA_SHORT_SYMBOL" in json.dumps(a["alpha:widget.ts"]))
    require("explicit alpha path selects file and excludes noise",
            FUNC in nodes(a["alpha:src/widget.ts"]) and not any(p=="src/noise.ts" for p,_ in nodes(a["alpha:src/widget.ts"])))
    require("explicit beta path selects file and excludes noise",
            ("foreign/solo.ts","onlyBetaExport") in nodes(a["beta:foreign/solo.ts"])
            and not any(p=="src/noise.ts" for p,_ in nodes(a["beta:foreign/solo.ts"])))

    if before is not None:
        # Only use a caller-supplied genuine fresh baseline. Never fabricate
        # JSON from historical count/path projections.
        eq("actual baseline fixture",before["fixture"],current["fixture"])
        eq("actual baseline upstream artifact",before["upstreamSha256"],current["upstreamSha256"])
        eq("actual original responses",before["upstreamAlphaMCP"],current["upstreamAlphaMCP"])
        for k,v in before["nativeMCP"].items():
            if k not in POSITIVES:
                eq("unchanged full baseline MCP "+k,v,a[k])
        for k,v in before["nativeCLI"].items():
            if k.replace(":explore:",":",1) not in POSITIVES:
                eq("unchanged full baseline CLI "+k,v,cli[k])
        for k,v in before["nativeTaskMCP"].items():
            eq("unchanged full baseline task MCP "+k,v,tasks[k])
    print(len(checks),"scope/control assertions pass")
    for label in checks:
        print("PASS",label)


def main():
    parser=argparse.ArgumentParser(description=__doc__,formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("binary",type=Path)
    parser.add_argument("upstream_cli",type=Path)
    parser.add_argument("output_json",type=Path)
    parser.add_argument("--capture-only",action="store_true")
    parser.add_argument("--baseline-json",type=Path)
    args=parser.parse_args()
    cw=args.binary.resolve(strict=True)
    up=args.upstream_cli.resolve(strict=True)
    # Pin original actual checkout, not just a filename.
    commit=subprocess.check_output(["git","-C",str(up.parent.parent.parent),"rev-parse","HEAD"],text=True).strip()
    assert commit==UPSTREAM_COMMIT,(commit,UPSTREAM_COMMIT)
    current=capture(cw,up)
    current["baseline_history"]="Original main202 raw receipt and binary lost; historical projections recorded separately, new responses actual."
    args.output_json.write_text(json.dumps(current,indent=2,ensure_ascii=False),encoding="utf-8")
    print("ACTUAL RECEIPT",args.output_json,sha(args.output_json),current["nativeSha256"])
    if not args.capture_only:
        check(current,json.load(open(args.baseline_json)) if args.baseline_json else None)


if __name__=="__main__":
    main()
