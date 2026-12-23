"""Actual source, CPython bytecode (not a dynamic target), rustc MIR, Roslyn symbols, and published CLI/SDK edges."""
import argparse, ast, dis, hashlib, json, os, re, shutil, subprocess, symtable, sys, tempfile, types
from pathlib import Path
H=Path(__file__).resolve().parent
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
def sha(p):
 with open(p,"rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def measure(up,sdk,cli,probe):
 with tempfile.TemporaryDirectory() as td:
  w=Path(td);env={**os.environ,"DOTNET_CLI_HOME":str(w),"DOTNET_CLI_TELEMETRY_OPTOUT":"1","DOTNET_NOLOGO":"1"};env.setdefault("LLVM_PROFILE_FILE",str(w/"p-%p.profraw"))
  def run(*cmd,input=None):return subprocess.check_output(cmd,cwd=w,env=env,input=input,text=True)
  def graph(*args):return json.loads(run(cli,"--db",db,"--repo","r","--json",*args))
  def written(label,name,s): (project/name).write_text(s);graph("index" if not db.exists() else "sync",project);return dict(case=label,source_sha256=hashlib.sha256(s.encode()).hexdigest())
  def verify(row,path,caller,wanted,qual=None):
   g=graph("callees",caller,"--file",path);ns={n["id"]:n for n in [g["root"],*g["nodes"]]};edges=[e for e in g["edges"] if e["kind"]=="calls" and ns[e["to"]["id"]]["kind"]=="method"]
   def nq(n):return ns[n]["filePath"]+":"+ns[n]["qualifiedName"]
   assert [(nq(e["to"]["id"]),e.get("semantics"))for e in edges]==([(path+":"+wanted,qual)]if wanted else []),(row,g)
   walk=json.loads(run(probe,"callGraph",db,"r",input=json.dumps({"id":g["root"]["id"],"depth":1})));sn={n["id"]:n for n in walk["result"]["nodes"]}
   se=[e for e in walk["result"]["edges"]if e["kind"]=="calls" and e["source"]==g["root"]["id"] and sn[e["target"]]["kind"]=="method"];assert walk["revision"]==g["revision"] and len(edges)==len(se),(row,walk)
   for e,x in zip(edges,se):
    assert (e["to"]["id"],e["line"],e["column"],e.get("semantics"))==(x["target"],x["line"],x["column"],x.get("semantics")),(e,x)
    reverse=graph("callers",x["target"]);assert any(a["from"]==e["from"] and a["to"]==e["to"] and a["kind"]=="calls" and a.get("semantics")==qual for a in reverse["edges"])
   row.setdefault("native",{})[caller]=[(nq(e["to"]["id"]),e["line"],e["column"],e.get("semantics"))for e in edges]
  original=run("git","-C",up,"show",PIN+":__tests__/resolution.test.ts")
  fx=json.loads(run("node",H/"fixtures.cjs",up,input=original));rows=[]
  project=w/"py";project.mkdir();db=w/"py.db";p=fx["Python (= T())"]["src"]
  (project/"other.py").write_text("class Logger:\n    def log(self):\n        return 2\n")
  for label,s,yes in [("python-unaltered",p,True),("python-parameter-shadows-class",p.replace("def use():","def use(Logger):"),False),("python-rebound",p.replace("return lg.log()","lg = object()\n    return lg.log()"),False),("python-patched",p+"\nLogger.log = lambda self: 0\n",False),("python-restored",p,True)]:
   row=written(label,"svc.py",s);co=compile(s,"svc.py","exec");method=next(c for c in co.co_consts if isinstance(c,types.CodeType)and c.co_name=="use")
   instructions=[(i.opname,i.argval)for i in dis.get_instructions(method)if i.opname.startswith("LOAD_") and isinstance(i.argval,str)];table=next(c for c in symtable.symtable(s,"svc.py","exec").get_children()if c.get_name()=="use")
   row["compiler"]={"class_global":table.lookup("Logger").is_global(),"local_lg":table.lookup("lg").is_local(),"loads":instructions,"static_only":True}
   assert table.lookup("lg").is_local()and any(v=="log" for _,v in instructions) and table.lookup("Logger").is_global()==("shadows"not in label)
   verify(row,"svc.py","use","Logger::log"if yes else None,"possible-virtual");rows.append(row)
  project=w/"rs";project.mkdir();db=w/"rs.db";r=fx["Rust (let x = T{})"]["src"];typed=fx["Rust (fn f(x: &T))"]["src"]
  (project/"unrelated.rs").write_text("pub struct Logger { pub n:i32 }\nimpl Logger {pub fn log(&self)->i32{self.n}}\n")
  for label,s,exp,compiled in [("rust-unaltered-literal",r,{"use_it":"Logger::log"},True),("rust-unaltered-borrows",typed,{"use_it":"Logger::log","use_other":"Other::log"},True),("rust-near-trait",r.replace("impl Logger { pub fn log", "trait Alias { fn log(&self)->i32; }\nimpl Alias for Logger { fn log"),{"use_it":None},True),("rust-bad-field",r.replace("n: 1","absent: 1"),{"use_it":None},False),("rust-restored",r,{"use_it":"Logger::log"},True)]:
   row=written(label,"svc.rs",s);cmd=["rustc","--crate-type=lib","--edition=2021","--crate-name","subject","--emit=mir","-o",w/"s.mir",project/"svc.rs"]
   cc=subprocess.run(cmd,cwd=w,env=env,capture_output=True,text=True);assert (cc.returncode==0)==compiled,(row,cc.stderr);row["mir"]={}
   if compiled:
    mir=(w/"s.mir").read_text()
    for name,want in exp.items():
     block=mir.split("fn "+name+"(",1)[1].split("\nfn ",1)[0];symbol=want or "<Logger as Alias>::log";assert re.search(r"= "+re.escape(symbol)+r"\(",block),(row,symbol,block);row["mir"][name]=symbol
   else:assert "E0560" in cc.stderr;row["diagnostic"]="E0560"
   for name,want in exp.items():verify(row,"svc.rs",name,want)
   rows.append(row)
  project=w/"cs";project.mkdir();db=w/"cs.db";s0=fx["C# (var x = new T)"]["src"];pub=s0.replace("void Log()","public void Log()")
  ros=next(sdk.glob("sdk/8.*/Roslyn/bincore"));refs=next(sdk.glob("packs/Microsoft.NETCore.App.Ref/8.*/ref/net8.0"));dot=sdk/"dotnet";csc=ros/"csc.dll";helper=w/"Inspect.dll"
  run(dot,csc,"-nologo","-noconfig","-nostdlib","-langversion:12","-target:exe","-out:"+str(helper),*["-r:"+str(f)for f in refs.glob("*.dll")],*["-r:"+str(ros/k)for k in ["Microsoft.CodeAnalysis.dll","Microsoft.CodeAnalysis.CSharp.dll"]],H/"Inspect.cs")
  for k in ["Microsoft.CodeAnalysis.dll","Microsoft.CodeAnalysis.CSharp.dll"]:shutil.copyfile(ros/k,w/k)
  (w/"Inspect.runtimeconfig.json").write_text(json.dumps({"runtimeOptions":{"tfm":"net8.0","framework":{"name":"Microsoft.NETCore.App","version":"8.0.0"}}}))
  for label,s,want,error in [("csharp-unaltered-private",s0,None,"CS0122"),("csharp-corrected-public",pub,"Logger::Log",None),("csharp-static-via-instance",pub.replace("public void Log","public static void Log"),None,"CS0176"),("csharp-renamed-rebound",pub.replace("Logger","Other"),"Other::Log",None),("csharp-restored-private",s0,None,"CS0122")]:
   row=written(label,"Svc.cs",s);obs=json.loads(run(dot,helper,refs,project/"Svc.cs"));assert obs["emitted"]==(error is None) and set(obs["diagnostics"])==({error}if error else set()) and len(obs["calls"])==1 and obs["calls"][0]["symbol"]==want,(row,obs)
   verify(row,"Svc.cs","Run",want);row["compiler"]=obs
   if want:assert row["native"]["Run"][0][1:3]==(obs["calls"][0]["line"],obs["calls"][0]["col"])
   rows.append(row)
  project=w/"java";project.mkdir();db=w/"java.db";base=fx["Java (T x = new T)"]["src"]
  (project/"Decoy.java").write_text("package elsewhere; class Logger { void log() {} }\n")
  jdk=["java","-m","jdk.compiler/com.sun.tools.javac.Main"];disasm=["java","-m","jdk.jdeps/com.sun.tools.javap.Main"]
  for i,(label,s,accessible)in enumerate([("java-unaltered",base,True),("java-inaccessible",base.replace("void log()","private void log()"),False),("java-renamed",base.replace("Logger","Other"),True),("java-restored",base,True)]):
   row=written(label,"Svc.java",s);classes=w/("out"+str(i));classes.mkdir()
   proc=subprocess.run([*jdk,"-proc:none","-d",classes,project/"Svc.java",project/"Decoy.java"],capture_output=True,text=True,cwd=w,env=env);assert (proc.returncode==0)==accessible,(label,proc.stderr)
   ty="Other"if label=="java-renamed"else"Logger"
   if accessible:
    code=run(*disasm,"-classpath",classes,"-c","Use")
    assert re.findall(r"invokevirtual\s+#\d+\s+// Method ((?:[\w/]+)\.log:\(\)V)",code)==[ty+".log:()V"],(label,code)
    row["javap"]=ty+".log:()V"
   else:assert "private access" in proc.stderr;row["diagnostic"]="private access"
   verify(row,"Svc.java","run",ty+"::log"if accessible else None,"possible-virtual");rows.append(row)
  return dict(upstream=PIN,source_sha256=hashlib.sha256(original.encode()).hexdigest(),origins={k:v["origin"]for k,v in fx.items()},javac=run(*jdk,"-version").strip(),native_sha256=sha(cli),sdk_probe_sha256=sha(probe),inputs={p.name:sha(p)for p in (H/"fixtures.cjs",H/"Inspect.cs",Path(__file__))},python=sys.version,roslyn=run(dot,csc,"-version").strip(),rustc=run("rustc","--version").strip(),cases=rows)
if __name__=="__main__":
 p=argparse.ArgumentParser();[p.add_argument(k,type=Path) for k in ("upstream","sdk","cli","probe","output")];v=p.parse_args();d=measure(*[k.resolve()for k in (v.upstream,v.sdk,v.cli,v.probe)]);v.output.write_text(json.dumps(d,indent=2)+"\n");print(len(d["cases"]),"controls passed")
