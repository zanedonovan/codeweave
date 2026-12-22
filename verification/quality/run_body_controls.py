"""Reproduce the exact original malformed expressions, compile edits offline, and query real CLI graph."""
import argparse,importlib.util,json,os,re,shutil,sqlite3,subprocess,tempfile
from pathlib import Path
import body_controls as P
from whole_body import HERE,PIN,need,sha,digest

def cmd(args,cwd,env):
    return subprocess.run(args,cwd=cwd,env=env,capture_output=True,text=True,timeout=120)
def ok(args,cwd,env):
    p=cmd(args,cwd,env);need(p.returncode==0,f"{args[0]} {args[1]} failed: {p.stderr[-300:]}");return p.stdout
def load_tool(path):
    spec=importlib.util.spec_from_file_location('body_quality_lane',path);v=importlib.util.module_from_spec(spec);spec.loader.exec_module(v);return v

def compile_one(src,ws,env):
    f=src.name
    if f=="main.go":
        version=ok(["go","version"],ws,env).strip();kind="go"
        r=cmd(["go","tool","compile","-o",str(ws/"obj.o"),f],src.parent,env)
        errors=[line.strip() for line in (r.stdout+r.stderr).splitlines() if line.strip()]
    elif shutil.which("dotnet",path=env["PATH"]):
        kind="roslyn";version=ok(["dotnet","--version"],ws,env).strip()
        match=re.fullmatch(r"(\d+)\.\d+\.\d+(?:[-+][\w.-]+)?",version);need(match,"unknown dotnet SDK")
        dest=ws/"compiler";dest.mkdir();(dest/f).write_bytes(src.read_bytes())
        # Target the installed SDK major's local reference pack; no NuGet source allowed.
        (dest/"fixture.csproj").write_text('<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net'+match[1]+'.0</TargetFramework><OutputType>Library</OutputType><NuGetAudit>false</NuGetAudit></PropertyGroup></Project>')
        (dest/"NuGet.Config").write_text('<configuration><packageSources><clear /></packageSources></configuration>')
        r=cmd(["dotnet","build","fixture.csproj","--nologo","--verbosity","quiet"],dest,env)
        errors=sorted(set(x.strip().replace(str(dest)+"/","") for x in (r.stdout+r.stderr).splitlines() if re.search(r"\berror [A-Z]{2,6}\d+:",x)))
    else:
        kind="mono";version=ok(["mcs","--version"],ws,env).strip()
        r=cmd(["mcs","-target:library","-out:"+str(ws/"sample.dll"),f],src.parent,env)
        errors=[x.strip() for x in (r.stdout+r.stderr).splitlines() if re.search(r"\berror [A-Z]{2,6}\d+:",x)]
    return dict(kind=kind,version=version,exit=r.returncode,diagnostics=errors)

def links(cli,src,ws,env,p,operation="index"):
    db=ws/"graph.sqlite";prefix=[cli,"--db",db,"--repo","controlled"]
    call=lambda *args:json.loads(ok([*prefix,*args],ws,env))
    call(operation,src.parent)
    listing=call("node","--file",src.name,"--symbols-only")
    need(listing["repo"]=="controlled" and listing["file"]==src.name and listing["truncated"] is False,"incomplete fixture declarations")
    def record(n):return [n["filePath"],n["kind"],n["name"],n["startLine"],n["qualifiedName"]]
    def symbol(k):
        matches=[n for n in listing["nodes"] if record(n)==k and n["repo"]=="controlled" and n["endLine"]==k[3]]
        need(len(matches)==1,"missing/nonunique single-line declaration: "+str(k));return matches[0]
    owner=symbol(p["source"]);returns=[]
    def walk(name,root):
        ans=call(name,root["id"],"--limit","64")
        need(ans["truncated"] is False and record(ans["root"])==record(root) and ans["root"]["id"]==root["id"],"wrong or partial root")
        ids={n["id"] for n in [ans["root"],*ans["nodes"]] if n["repo"]=="controlled"}
        result=set()
        for e in ans["edges"]:
            a,b=e["from"],e["to"];need(a["repo"]==b["repo"]=="controlled" and a["id"] in ids and b["id"] in ids,"invalid endpoint")
            if e["kind"]=="calls":result.add((a["id"],b["id"]))
        return result
    callees=walk("callees",owner)
    with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as db_ro:
        for t in p["targets"]:
            target=symbol(t);edge=owner["id"],target["id"]
            count,=db_ro.execute("SELECT COUNT(*) FROM edge WHERE repo='controlled' AND src=? AND dst=? AND kind='calls'",edge).fetchone()
            need(count in (0,1),"unexpected duplicate direct-call fact")
            returns.append({"owner":p["source"],"target":t,"graph":bool(count),"callees":edge in callees,"callers":edge in walk("callers",target)})
    return returns

def replay(up,cli):
    res=load_tool(HERE.parent/"resolution_bodies/run.py");sha_before=digest(cli);rows=[]
    for p in P.plans():
        original,inputs=P.body_sources(up,p);vs=[]
        for v,body in inputs:
            with tempfile.TemporaryDirectory() as work:
                ws=Path(work);d=ws/"src";d.mkdir();src=d/p["file"];src.write_bytes(body.encode());home=ws/"home";home.mkdir()
                env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home),LLVM_PROFILE_FILE=str(ws/"%p.profraw"),DOTNET_CLI_HOME=str(home),
                        DOTNET_NOLOGO="1",DOTNET_SKIP_FIRST_TIME_EXPERIENCE="1",DOTNET_CLI_TELEMETRY_OPTOUT="1",DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE="1",
                        GOTOOLCHAIN="local",GOPROXY="off")
                vs.append({"name":v["name"],"source_sha256":sha(src.read_bytes()),"compiler":compile_one(src,ws,env),"links":links(cli,src,ws,env,p)})
        with tempfile.TemporaryDirectory() as work:
            prior=inputs[0][1];fixed=next(body for v,body in inputs if v["name"]=="corrected")
            need(original.count(prior)==1,"cannot uniquely repair fixture bytes, refusing to alter assertions")
            one=res.portable.lane(Path(work),up,cli,True,{"resolution":original.replace(prior,fixed).encode()},require_assertions=True,pattern="^"+re.escape(p["title"])+"$",
                expected_count=1,adapter_path=HERE.parent/"resolution_bodies/adapter.mjs",alias_names=res.ALIASES)
        rows.append({"line":p["line"],"variants":vs,"corrected_body":one[("resolution.test.ts",p["title"])]})
    need(digest(cli)==sha_before,"CLI changed")
    return {"upstream":PIN,"cli_sha256":sha_before,"policy_sha256":P.POLICY_SHA,"cases":rows}
if __name__=="__main__":
    q=argparse.ArgumentParser(description=__doc__);q.add_argument("upstream",type=Path);q.add_argument("cli",type=Path);q.add_argument("out",type=Path);a=q.parse_args()
    a.out.write_text(json.dumps(replay(a.upstream.resolve(),a.cli.resolve()),indent=2)+"\n")
