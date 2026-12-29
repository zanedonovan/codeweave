#!/usr/bin/env python3
"""Pair actual MCP calls on identical public source files. Output bytes are not tokens or task quality."""
import argparse, hashlib, json, os, re, select, subprocess, tempfile
from pathlib import Path

PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
QUERIES = [
    ("exact-symbol","getExploreOutputBudget","src/mcp/tools.ts","getExploreOutputBudget"),
    ("class-and-neighbors","GraphTraverser","src/graph/traversal.ts","GraphTraverser"),
    ("filename","sqlite-adapter.ts","src/db/sqlite-adapter.ts","createDatabase"),
    ("multi-term","batch-budget.ts runBatchWriteChunkWithRetry","src/db/batch-budget.ts","runBatchWriteChunkWithRetry"),
    ("broad","store",None,None),
    ("negative","unmatched_4ab7912a",None,None),
]

def ordered_json_groups(nodes):
    groups={}
    for node in nodes:
        key=(node["repo"],node["filePath"])
        group=groups.setdefault(key,{"repo":key[0],"path":key[1],"source":[]})
        code=node.get("code",{}).get("text","")
        if code: group["source"].append(code)
    return list(groups.values())


def ordered_markdown_groups(text):
    """Associate source fences with the preceding displayed file, never a lookalike in code."""
    groups={}; current=None; fence=None; body=[]
    for line in text.splitlines():
        if fence:
            close=re.fullmatch(r"[ ]{0,3}([`~]+)[ ]*",line)
            if close and set(close[1])=={fence[0]} and len(close[1])>=len(fence):
                if current is not None: current["source"].append("\n".join(body))
                fence=None; body=[]
            else: body.append(line)
            continue
        start=re.match(r"^[ ]{0,3}(`{3,}|~{3,})",line)
        if start:
            fence=start[1]; body=[]; continue
        header=re.match(r"^\*\*`([^`]+)`\*\*(.*)$",line)
        metadata=re.match(r"^Indexed symbols without displayed source: `([^`]+)`(.*)$",line)
        if header or metadata:
            path,tail=(header or metadata).groups()
            owner=re.search(r"\(repo `([^`]+)` at `[^`]+`\)",tail)
            repo=owner[1] if owner else None
            current=groups.setdefault((repo,path),{"repo":repo,"path":path,"source":[]})
        elif line.startswith("**") or line.startswith("#"):
            current=None
    return list(groups.values())


def group_metrics(groups,file,marker,expected_repo=None):
    paths=[{"repo":g["repo"],"path":g["path"]} for g in groups]
    return {"ordered_displayed_groups":paths,
            "ordered_source_groups":[p for p,g in zip(paths,groups) if g["source"]],
            "source_contains_expected_symbol_in_expected_file":any(
                g["path"]==file and (expected_repo is None or g["repo"]==expected_repo)
                and any(marker in block for block in g["source"]) for g in groups
            ) if file and marker else None}

def rpc(cmd,env,root,expected_budget):
    process=subprocess.Popen(cmd,cwd=root,env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,bufsize=0)
    def send(method,id=None,**params):
        payload={"jsonrpc":"2.0","method":method,"params":params}
        if id is not None: payload["id"]=id
        process.stdin.write((json.dumps(payload)+"\n").encode())
        if id is None:return
        while select.select([process.stdout],[],[],40)[0]:
            line=process.stdout.readline()
            if not line:raise RuntimeError("MCP server closed")
            response=json.loads(line)
            if response.get("id")==id:
                if "error" in response:raise RuntimeError(response["error"])
                return response["result"]
        raise TimeoutError(method)
    try:
        send("initialize",1,protocolVersion="2025-11-25",capabilities={},clientInfo={"name":"explore-probe","version":"1"})
        send("notifications/initialized")
        rows=[]
        for i,(category,query,file,marker) in enumerate(QUERIES,2):
            result=send("tools/call",i,name="spannercg_explore",arguments={"query":query})
            if result.get("isError"): raise RuntimeError(result)
            text="\n".join(c["text"] for c in result["content"] if c.get("type")=="text")
            if text.lstrip().startswith("{"):
                graph=json.loads(text); nodes=graph["nodes"]
                if expected_budget:
                    assert 0 < len(text.encode()) <= graph["outputByteBudget"] <= 25000, "missing or violated compact JSON budget"
                    assert sum(len(n.get("code",{}).get("text","").encode()) for n in nodes) == graph["sourceBytes"]
                    keys={(n["repo"],n["id"]) for n in nodes}
                    assert all((e[side]["repo"],e[side]["id"]) in keys for e in graph["edges"] for side in ("from","to"))
                count=len(nodes); paths=sorted({n["filePath"] for n in nodes})
                cites=file in paths if file else None
                has_body=any(n.get("filePath")==file and marker in n.get("code",{}).get("text","") for n in nodes) if marker else None
                scope="JSON nodes; code is the per-node indexed snippet"
                groups=ordered_json_groups(nodes)
            else:
                summary=re.search(r"Found (\d+) symbols? across (\d+) files?",text)
                paths=sorted(set(re.findall(r"^\*\*`([^`]+)`\*\*",text,flags=re.MULTILINE)))
                count=int(summary.group(1)) if summary else None
                cites=file in paths if file else None
                fences=re.findall(r"^`{3}[^\n]*\n(.*?)^`{3}",text,flags=re.MULTILINE|re.DOTALL)
                has_body=any(marker in fence for fence in fences) if marker else None
                scope="original renderer's Found N symbols; marker in any fenced source, not a relevance score"
                groups=ordered_markdown_groups(text)
            rows.append(dict(case=category,query=query,utf8_content_bytes=len(text.encode()),displayed_symbols=count,
                displayed_paths=paths,expected_file_returned=cites,source_contains_expected_symbol=has_body,
                count_definition=scope,
                **group_metrics(groups,file,marker,"sample" if text.lstrip().startswith("{") else None)))
        return rows
    finally:
        process.stdin.close()
        try:process.wait(timeout=5)
        except subprocess.TimeoutExpired:process.terminate();process.wait(timeout=5)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--upstream",type=Path,required=True,help="Built checkout at the pinned revision")
    parser.add_argument("--binary",type=Path,required=True)
    parser.add_argument("--expect-budget",action="store_true",help="Require new first-party JSON size, graph and source accounting")
    parser.add_argument("--scope",choices=["graph-and-db","local-query"],default="graph-and-db")
    parser.add_argument("--revision",required=True,help="Verified Rust binary source revision")
    parser.add_argument("--output",type=Path,required=True)
    opt=parser.parse_args()
    up=opt.upstream.resolve();binary=opt.binary.resolve()
    def git(*args):return subprocess.check_output(["git","-C",up,*args])
    if git("rev-parse","HEAD").decode().strip()!=PIN:raise RuntimeError("wrong upstream checkout")
    names=git("ls-tree","-r","--name-only",PIN,"src/graph","src/db","src/mcp/tools.ts").decode().splitlines()
    names=[n for n in names if n.endswith(".ts")]
    if opt.scope == "local-query":
        names=[n for n in names if n.startswith("src/graph/") or n in {
             "src/db/batch-budget.ts","src/db/queries.ts","src/db/sqlite-adapter.ts",
             "src/db/sqlite-store.ts","src/db/static-subgraph.ts","src/mcp/tools.ts"}]
    with tempfile.TemporaryDirectory() as work:
        d=Path(work); digest=hashlib.sha256(); corpfiles={n:git("show",f"{PIN}:{n}") for n in names}
        for n,b in corpfiles.items(): digest.update(n.encode()+b"\x00"+b+b"\x00")
        results={}
        for engine in ("upstream","rust"):
            root=d/engine;root.mkdir();home=d/(engine+"-home");home.mkdir()
            for n,b in corpfiles.items():
                p=root/n;p.parent.mkdir(parents=True,exist_ok=True);p.write_bytes(b)
            env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home),SPANNERCG_KERNEL="0",SPANNERCG_NO_DAEMON="1",
                     SPANNERCG_NO_WATCH="1",SPANNERCG_WORKERS="2",SPANNERCG_MCP_TOOLS="explore")
            if engine=="upstream":
                cli=["node",str(up/"dist/bin/codegraph.js")]
                index=[*cli,"index",root,"--quiet","--store-source"]; serve=[*cli,"serve","--mcp","--no-watch","--path",root]
            else:
                cli=[binary,"--db",d/"graph.db","--repo","sample"]
                index=[*cli,"index",root,"--store-source"];serve=[*cli,"serve","--mcp"]
            completed = subprocess.run(index,cwd=root,env=env,capture_output=True,timeout=240)
            if completed.returncode:
                results[engine]={"index_failed":True,"diagnostic":completed.stderr.decode(errors="replace")[-1500:]}
                continue
            results[engine]=rpc(serve,env,root,opt.expect_budget and engine=="rust")
        if opt.expect_budget and isinstance(results["rust"], dict): raise RuntimeError(results["rust"])
        notes=["Only UTF-8 bytes of the returned text content, not wire bytes, tokens, model turns, quality or cost savings.",
               "Different result formats: original Markdown vs Rust JSON text; symbol counts are not necessarily equivalent.",
               "Files are real, pinned public code. Queries are chosen probes; not a representative end-user trial or full repository."]
        opt.output.write_text(json.dumps(dict(upstream_revision=PIN,rust_revision=opt.revision,scope=opt.scope,corpus_files=names,corpus_file_count=len(names),
              corpus_bytes=sum(map(len,corpfiles.values())),corpus_sha256=digest.hexdigest(),results=results,limitations=notes),indent=2)+"\n")
        for name,rows in results.items():
            if isinstance(rows,dict):
                print(name,rows);continue
            print(name,[(r["case"],r["utf8_content_bytes"],r["displayed_symbols"],r["expected_file_returned"],r["source_contains_expected_symbol"]) for r in rows])

if __name__=="__main__":main()
