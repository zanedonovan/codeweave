#!/usr/bin/env python3
"""Exercise both real stdio implementations against the same tiny, non-executed sources."""
import argparse, json, os, select, subprocess, tempfile
from pathlib import Path

UPSTREAM = "0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
QUERIES = {
    "explore": ({"query": "subtotal"}, "subtotal"),
    "search": ({"query": "subtotal"}, "subtotal"),
    "node": ({"symbol": "subtotal", "includeCode": True}, "subtotal"),
    "callers": ({"symbol": "subtotal"}, "invoice"),
    "callees": ({"symbol": "invoice"}, "subtotal"),
    "impact": ({"symbol": "subtotal", "depth": 2}, "invoice"),
    "files": ({"format": "flat"}, "billing.py"),
    "status": ({}, None),
    "list_repos": ({}, None),
}

def inspect(cmd, env, cwd, schema_only=False):
    observed = {}
    with subprocess.Popen(cmd, cwd=cwd, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, bufsize=0) as proc:
        def send(method, num=None, params=None):
            obj = {"jsonrpc": "2.0", "method": method}
            if num is not None: obj["id"] = num
            if params is not None: obj["params"] = params
            proc.stdin.write((json.dumps(obj)+"\n").encode())
            if num is None: return
            while select.select([proc.stdout], [], [], 30)[0]:
                line = proc.stdout.readline()
                if not line: raise AssertionError(("server EOF", method))
                reply = json.loads(line)
                if reply.get("id") == num: return reply
            raise TimeoutError(method)
        try:
            res=send("initialize", 1, {"protocolVersion":"2025-11-25","capabilities":{},
                    "clientInfo":{"name":"offline-paired-qa","version":"1"}})["result"]
            observed["protocolVersion"] = res.get("protocolVersion")
            send("notifications/initialized")
            listing=send("tools/list", 2, {})["result"]["tools"]
            tools={t["name"].removeprefix("spannercg_"):t["inputSchema"] for t in listing}
            if schema_only: return sorted(tools)
            assert set(tools)==set(QUERIES),list(tools)
            observed["tools"]={}
            for i,(name,(arguments,needle)) in enumerate(QUERIES.items(), 3):
                schema=tools[name]; props=schema.get("properties",{})
                r=send("tools/call", i, {"name":"spannercg_"+name,"arguments":arguments})
                result=r.get("result",{}); content=result.get("content",[])
                txt="\n".join(x.get("text","") for x in content)
                observed["tools"][name]={
                    "param_types":{s:p.get("type") for s,p in sorted(props.items())},
                    "required": sorted(schema.get("required",[])),
                    "nonempty":bool(txt), "is_error":bool(r.get("error") or result.get("isError")),
                    "expected_string":needle, "expected_present":needle in txt if needle else None,
                    "text_repr": "JSON" if txt.lstrip().startswith(("{","[")) else "text",
                }
        finally:
            proc.stdin.close()
            try: proc.wait(3)
            except subprocess.TimeoutExpired: proc.terminate()
    return observed

def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument("upstream",type=Path);parser.add_argument("binary",type=Path)
    parser.add_argument("--adaptive", action="store_true",help="also verify the Rust upstream-surface compatibility mode")
    a=parser.parse_args();adaptive=a.adaptive;up=a.upstream.resolve();binary=a.binary.resolve()
    assert subprocess.check_output(["git","-C",up,"rev-parse","HEAD"],text=True).strip()==UPSTREAM
    with tempfile.TemporaryDirectory() as work:
        d=Path(work);root=d/"billing";root.mkdir();(d/"home").mkdir()
        (root/"billing.py").write_text("def subtotal():\n    return 23\n\ndef invoice():\n    return subtotal()\n")
        env=dict(os.environ, HOME=str(d/"home"), XDG_CONFIG_HOME=str(d/"home"), SPANNERCG_KERNEL="0",
                 SPANNERCG_NO_DAEMON="1", SPANNERCG_NO_WATCH="1", SPANNERCG_WORKERS="2",
                 SPANNERCG_MCP_TOOLS=",".join(QUERIES))
        original=["node",str(up/"dist/bin/codegraph.js")]
        rust=[str(binary),"--db",str(d/"g.db"),"--repo","billing"]
        def index():
            for cmd in [[*original,"index",root,"--quiet","--store-source"],[*rust,"index",root,"--store-source"]]:
                subprocess.run(cmd,env=env,capture_output=True,check=True)
        index()
        orig_cmd=[*original,"serve","--mcp","--no-watch","--path",str(root)]
        rust_cmd=[*rust,"serve","--tools","all"]
        small={"upstream":inspect(orig_cmd,env,root,True),"rust":inspect(rust_cmd,env,root,True)}
        if adaptive:
            small["rust_upstream_surface"]=inspect(rust_cmd+["--upstream-surface"],env,root,True)
            assert small["rust_upstream_surface"]==small["upstream"]
        pad=root/"padding";pad.mkdir()
        for i in range(499): (pad/f"pad{i}.py").write_text(f"def pad{i}():\n    return {i}\n")
        index()
        a=inspect([*original,"serve","--mcp","--no-watch","--path",str(root)],env,root)
        b=inspect([*rust,"serve","--tools","all"],env,root)
        result={"upstream_commit":UPSTREAM,"small_checkout_advertised_with_all_opted_in":small,"scenario":"same 500-file local SQLite fixture (billing.py + 499 unrelated functions); all nine opted in. Search string presence is not output or graph parity.","upstream":a,"rust":b}
        if adaptive:
            large=inspect(rust_cmd+["--upstream-surface"],env,root,True)
            assert set(large)==set(QUERIES)
            result["large_checkout_rust_upstream_surface"]=large
        print(json.dumps(result,indent=2))
        for tool,t in b["tools"].items():
            assert t["nonempty"] and not t["is_error"] and t["expected_present"] is not False,(tool,t)
if __name__=="__main__":main()
