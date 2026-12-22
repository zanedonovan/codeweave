"""Public-checkout typed query witnesses across two real CLI and two stdio MCP sessions."""
from contextlib import contextmanager
import json
from pathlib import Path
import re
import select
import subprocess


class Session:
    def __init__(self, process):
        self.p=process
        self.i=0
    def send(self, method, params, notification=False):
        frame={"jsonrpc":"2.0","method":method,"params":params}
        if not notification:
            self.i+=1;frame["id"]=self.i
        self.p.stdin.write((json.dumps(frame)+"\n").encode())
        self.p.stdin.flush()
        if notification:return
        while select.select([self.p.stdout],[],[],30)[0]:
            line=self.p.stdout.readline(2_097_154)
            if not line or len(line)>2_097_153 or not line.endswith(b"\n"):raise ValueError("incomplete or oversized MCP reply")
            reply=json.loads(line)
            if reply.get("id")==self.i:
                if "error" in reply:raise ValueError(f"{method} returned a protocol error")
                return reply["result"]
        raise TimeoutError(method)
    def tool(self, name, args):
        result=self.send("tools/call",{"name":"spannercg_"+name,"arguments":args})
        if result.get("isError"): raise ValueError(f"{name} returned a tool error")
        return "\n".join(c["text"] for c in result["content"] if c.get("type")=="text")


@contextmanager
def session(command,env,project,log):
    with log.open("ab") as err, subprocess.Popen(command,env=env,cwd=project,stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,stderr=err,bufsize=0) as p:
        s=Session(p)
        try:
            hello=s.send("initialize",{"protocolVersion":"2025-11-25","capabilities":{},
                "clientInfo":{"name":"public-source-acceptance","version":"1"}})
            if hello["protocolVersion"] not in {"2024-11-05","2025-11-25"}:raise ValueError("unsupported negotiated protocol")
            s.send("notifications/initialized",{},True)
            tools={x["name"] for x in s.send("tools/list",{})["tools"]}
            if not {"spannercg_search","spannercg_node"} <= tools:raise ValueError("read tools not advertised")
            yield s,sorted(tools),hello["protocolVersion"]
            p.stdin.close()
            if p.wait(timeout=10):raise ValueError("MCP process did not shut down successfully")
        finally:
            if p.poll() is None:p.kill()


def key(n):
    return [n["name"],n["kind"],n["filePath"],n["startLine"]]


def exact_search(value, term, original, mcp):
    if original and mcp:
        hits=[[n,k,p,int(line)] for n,k,p,line in re.findall(
            r"(?m)^\*\*([^*\n]+)\*\* \(([^)\n]+)\)\n([^\n]+):(\d+)\s*$",value)]
    else:
        obj=json.loads(value)
        hits=[key(row["node"]) for row in obj] if original else [key(n) for n in obj["nodes"]]
    return sorted(h for h in hits if h[0]==term)


def node_witness(value, original):
    if original:
        m=re.search(r"(?m)^\*\*([^*\n]+)\*\* \(([^)\n]+)\)",value)
        loc=re.search(r"(?m)^\*\*Location:\*\* ([^\n]+):(\d+)$",value)
        if not m or not loc:raise ValueError("upstream node reply did not identify a source location")
        rows=re.findall(r"(?m)^\*\*Called by ←\*\*[^\n]*",value)
        caller=any(re.search(r"\bsearch\s*\(crates/core/src/search\.rs:6\)",row) for row in rows)
        return {"definition":[m[1],m[2],loc[1],int(loc[2])],"caller_search_at_6":caller}
    obj=json.loads(value)
    if obj.get("ambiguous") or len(obj["nodes"])!=1: raise ValueError("port returned ambiguous or missing symbol")
    n=obj["nodes"][0];want=["search","function","crates/core/src/search.rs",6]
    callers={a["id"]:a for a in n["callers"]["nodes"]}
    caller=any(e["kind"]=="calls" and e["to"]["id"]==n["id"] and e["from"]["id"] in callers
               and key(callers[e["from"]["id"]])==want for e in n["callers"]["edges"])
    return {"definition":key(n),"caller_search_at_6":caller}


def query_phase(binary,original_cli,project,db,repo,original,name,absent,env,log):
    source_file="crates/core/src/search.rs"
    cli=[*original_cli] if original else [binary,"--db",db,"--repo",repo]
    mcp=cli+(["serve","--mcp","--no-watch","--path",project] if original else ["serve","--mcp","--tools","search,node"])
    def text(*cmd):
        with log.open("ab") as err:
            return subprocess.check_output(cmd,cwd=project,env=env,stderr=err,timeout=60,text=True)
    opt=["--path",project] if original else []
    outcomes=[]
    with session(mcp,env,project,log) as (s,tools,protocol):
        for term,wanted in [(name,[[name,"function",source_file,150]]),
                            ("open_read_only",[["open_read_only","method","crates/core/src/store.rs",63]]),(absent,[])]:
            x=exact_search(text(*cli,"query",term,"--limit","30",*(["--json"] if original else []),*opt),term,original,False)
            y=exact_search(s.tool("search",{"query":term,"limit":30}),term,original,True)
            outcomes.append({"op":"search","term":term,"expected":wanted,"cli":x,"mcp":y,"pass":x==y==wanted})
        wanted={"definition":[name,"function",source_file,150],"caller_search_at_6":True}
        x=node_witness(text(*cli,"node",name,"--file",source_file,*opt),original)
        y=node_witness(s.tool("node",{"symbol":name,"file":source_file}),original)
        outcomes.append({"op":"node","term":name,"expected":wanted,"cli":x,"mcp":y,"pass":x==y==wanted})
    return {"protocol":protocol,"advertised":tools,"queries":outcomes,"pass":all(q["pass"] for q in outcomes)}
