"""Public-checkout typed query witnesses across two real CLI and two stdio MCP sessions."""
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import re
import select
import signal
import stat
import subprocess


def stop_http(process):
    """Stop only the direct HTTP child through its actual graceful Ctrl-C path."""
    if process.poll() is not None:
        raise ValueError("HTTP process exited before graceful stop")
    try:
        process.send_signal(signal.SIGINT)
        if process.wait(timeout=12) != 0:
            raise ValueError("HTTP process did not shut down successfully")
    finally:
        if process.poll() is None:
            process.kill()
            process.wait(timeout=5)


def owned_cli(command, *, cwd, env, timeout):
    """Run one direct child, preserving its real output, exit and profile identity."""
    with subprocess.Popen(command, cwd=cwd, env=env, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE) as process:
        try:
            stdout, stderr = process.communicate(timeout=timeout)
            return process.pid, subprocess.CompletedProcess(command, process.returncode,
                                                             stdout, stderr)
        finally:
            if process.poll() is None:
                process.kill()
                process.communicate(timeout=5)


def process_receipt(processes, pid, role, rc):
    if (type(pid) is not int or pid <= 0 or type(rc) is not int or rc < 0
            or role not in ('cli', 'http', 'mcp') or (role != 'cli' and rc != 0)
            or any(row['pid'] == pid for row in processes)):
        raise ValueError("unqualified direct portal process")
    processes.append({'pid': pid, 'role': role, 'rc': rc})


def fixture_inventory(root):
    """Hash only held, bounded, ordinary, single-link authored fixture leaves."""
    result = {}
    visited = 0
    total = 0
    fields = ('st_dev', 'st_ino', 'st_mode', 'st_nlink', 'st_size', 'st_mtime_ns', 'st_ctime_ns')
    def identity(info):
        return tuple(getattr(info, key) for key in fields)
    def stamp(fd):
        return identity(os.fstat(fd))
    def entry(fd, name):
        return os.stat(name, dir_fd=fd, follow_symlinks=False)
    directory = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
    read = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK

    def scan(fd, parts):
        nonlocal visited, total
        before = stamp(fd)
        names = sorted(os.listdir(fd))
        for name in names:
            visited += 1
            if visited > 256:
                raise ValueError("portal fixture inventory exceeds limit")
            info = entry(fd, name)
            expected = identity(info)
            relative = (*parts, name)
            if stat.S_ISDIR(info.st_mode):
                child = os.open(name, directory, dir_fd=fd)
                try:
                    if stamp(child) != expected:
                        raise ValueError("portal fixture directory changed")
                    scan(child, relative)
                    if stamp(child) != expected:
                        raise ValueError("portal fixture directory changed")
                finally:
                    os.close(child)
            elif stat.S_ISREG(info.st_mode) and info.st_nlink == 1 and info.st_size <= 1024*1024:
                total += info.st_size
                if total > 4*1024*1024:
                    raise ValueError("portal fixture bytes exceed limit")
                child = os.open(name, read, dir_fd=fd)
                with os.fdopen(child, 'rb') as stream:
                    if stamp(child) != expected:
                        raise ValueError("portal fixture changed before hashing")
                    raw = stream.read(1024*1024+1)
                    if len(raw) != info.st_size or stamp(child) != expected:
                        raise ValueError("portal fixture changed while hashing")
                result['/'.join(relative)] = hashlib.sha256(raw).hexdigest()
            else:
                raise ValueError("unsafe portal fixture leaf")
            if identity(entry(fd, name)) != expected:
                raise ValueError("portal fixture path changed")
        if sorted(os.listdir(fd)) != names or stamp(fd) != before:
            raise ValueError("portal fixture inventory changed")

    if root.resolve() != root:
        raise ValueError("noncanonical portal fixture root")
    expected = identity(root.lstat())
    fd = os.open(root, directory)
    try:
        if stamp(fd) != expected:
            raise ValueError("portal fixture root changed")
        scan(fd, ())
        if stamp(fd) != expected or identity(root.lstat()) != expected or root.resolve() != root:
            raise ValueError("portal fixture root changed")
    finally:
        os.close(fd)
    return dict(sorted(result.items()))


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
            if p.poll() is None:
                p.kill()
                p.wait(timeout=5)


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
