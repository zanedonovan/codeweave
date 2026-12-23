"""Actual Kotlin/JavacTask/go-types controls and local public archive relations.
Only fixed, inert compiler probe source is executed; no checkout scripts or user programs.
"""
import hashlib,json,os,sqlite3,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
def sha(p):
 with open(p,"rb")as f:return hashlib.file_digest(f,"sha256").hexdigest()
def measure(up,kotlin,old=None,cli=None,preflight=False):
 source=subprocess.check_output(["git","-C",up,"show",PIN+":__tests__/extraction.test.ts"])
 fx=json.loads(subprocess.check_output(["node",H/"fixtures.cjs",up],input=source));rows=[]
 with tempfile.TemporaryDirectory()as d:
  w=Path(d);env={**os.environ,"GOPROXY":"off","GO111MODULE":"off","GOWORK":"off","GOTOOLCHAIN":"local"}
  def run(*cmd,accepted=True):
   local=env.copy()
   if cmd[0]==old or preflight:local["LLVM_PROFILE_FILE"]=os.devnull
   p=subprocess.run(cmd,cwd=w,env=local,capture_output=True,text=True,timeout=120)
   assert (p.returncode==0)==accepted,(cmd,p.stdout,p.stderr)
   return p.stdout if accepted else p.stderr
  javaclasses=w/"javaprobe";javaclasses.mkdir()
  run("java","-m","jdk.compiler/com.sun.tools.javac.Main","-proc:none","-d",javaclasses,H/"ReadSymbol.java")
  goprobe=w/"goprobe";run("go","build","-o",goprobe,H/"types.go")
  def put(root,data):
   root.mkdir(exist_ok=True,parents=True)
   for p,s in data.items():
    f=root/p;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(s)
  def compile_kt(root,data,expected=True):
   put(root,data);common=[root/p for p in data if "/commonMain/"in p];ks=[root/p for p in data if p.endswith(".kt")];out=root.parent/"classes"
   cmd=["java","-Djava.awt.headless=true","-cp",str(kotlin/"lib/*"),"org.jetbrains.kotlin.cli.jvm.K2JVMCompiler","-kotlin-home",str(kotlin),"-jvm-target","17","-Xmulti-platform","-Xexpect-actual-classes","-Xcommon-sources="+",".join(map(str,common)),"-d",out,*ks]
   result=run(*cmd,accepted=expected)
   return out,result
  def compile_java(root,data,expected=True):
   put(root,data);return run("java","-cp",javaclasses,"ReadSymbol",*[root/p for p in data],accepted=expected)
  def compile_go(root,data,expected=True):
   put(root,data);return run(goprobe,*[root/p for p in data if p.endswith(".go")],accepted=expected)
  def query(exe,db,*args,ok=True):
   r=run(exe,"--db",db,"--repo","r","--json",*args,accepted=ok)
   return json.loads(r)if ok else r
  def archive(db):
   c=sqlite3.connect(db.resolve().as_uri()+"?mode=ro",uri=True)
   try:
    nodes={n["id"]:n for data, in c.execute("SELECT data FROM node WHERE repo='r'") for n in [json.loads(data)]}
    edges=[e for data, in c.execute("SELECT data FROM file WHERE repo='r'")for e in json.loads(data)["edges"]]
    return nodes,edges
   finally:c.close()
  def relations(db,basis):
   n,e=archive(db);out=[]
   for r in e:
    if (r.get("metadata")or{}).get("basis")!=basis:continue
    a,b=n[r["source"]],n[r["target"]];out.append((a["filePath"],a["name"],b["filePath"],b["name"],r["kind"]))
   return sorted(out)
  def snap(db):
   c=sqlite3.connect(db.resolve().as_uri()+"?mode=ro",uri=True)
   try:return [*c.execute("SELECT id,revision FROM repo ORDER BY 1")],[*c.execute("SELECT id,repo,path,qname FROM node ORDER BY 1,2,3,4")],[*c.execute("SELECT repo,src,dst,kind,line,col,provenance FROM edge ORDER BY 1,2,3,4,5,6,7")]
   finally:c.close()
  def init_graph(root,key,basis):
   db=w/(key+".sqlite")
   query(old,db,"index",root);assert not relations(db,basis),(key,"previous unexpectedly had new basis")
   rep=query(cli,db,"sync",root);assert rep["published"]or preflight,(key,rep)
   if not rep["published"]:db=w/(key+"-preflight.sqlite");query(cli,db,"index",root)
   assert not query(cli,db,"sync",root)["published"]
   return db
  def depend(db,file,name,consumer,caller=None):
   n,_=archive(db);matches=[k for k,v in n.items()if v["filePath"]==file and v["name"]==name];assert len(matches)==1,(file,name,matches)
   r=query(cli,db,"impact",matches[0],"--depth","3")
   assert any(v["filePath"]==consumer and(caller is None or v["name"]==caller)for v in r["nodes"]),r
  def fresh(root,db,key):
   other=w/(key+"-fresh.sqlite");query(cli,other,"index",root);assert snap(other)==snap(db)
  k="5193";root=w/k;data=fx[k];_,err=compile_kt(root,data,False)
  assert "does not have default constructor" in err and "unresolved reference 'describe'" in err,err
  repaired=dict(data);repaired["src/commonMain/Caller.kt"]=repaired["src/commonMain/Caller.kt"].replace("return Platform().describe() + v",'return v ?: ""')
  out,_=compile_kt(root,repaired)
  javap=run("java","-m","jdk.jdeps/com.sun.tools.javap.Main","-classpath",out,"-c","demo.CallerKt")
  assert "demo/internal/SystemPropsKt.systemProp" in javap,javap
  row=dict(case=k,compiler="Kotlin JVM common+actual corrected unrelated constructor use",observed="demo.internal.SystemPropsKt.systemProp",originalCompilerRejected=True,correction="return v ?: <empty string>",correctedCompilerAccepted=True,correctedSourceSha256=hashlib.sha256(repaired["src/commonMain/Caller.kt"].encode()).hexdigest())
  if cli:
   put(root,data);basis="kotlin-source-set-declaration";db=init_graph(root,k,basis)
   assert len(relations(db,basis))==2 and all(r[-1]=="references"for r in relations(db,basis))
   depend(db,"src/jvmMain/SystemProps.kt","systemProp","src/commonMain/Caller.kt","useIt");row["relations"]=relations(db,basis)
   bad=dict(data);bad["src/jvmMain/SystemProps.kt"]=bad["src/jvmMain/SystemProps.kt"].replace("name: String","name: Int").replace("System.getProperty(name)","null")
   bad_repaired=dict(bad);bad_repaired["src/commonMain/Caller.kt"]=repaired["src/commonMain/Caller.kt"]
   _,err=compile_kt(root,bad_repaired,False);assert "systemProp" in err
   put(root,bad);query(cli,db,"sync",root);assert not any(r[1]=="systemProp"for r in relations(db,basis));row["mismatchCompilerRejected"]=True
   put(root,data);query(cli,db,"sync",root);fresh(root,db,k)
  rows.append(row)
  k="5272";root=w/k;bad=fx[k];_,err=compile_kt(root,bad,False);assert "acquire" in err,err
  repaired={p:s.replace("fun acquire()","fun lock()")for p,s in bad.items()};compile_kt(root,repaired)
  rows.append(dict(case=k,originalCompilerRejected=True,correction="lock() not acquire()",correctedCompilerAccepted=True,graphClaim=False))
  k="6224";root=w/k;data=fx[k];compile_kt(root,data);row=dict(case=k,compiler="Kotlin JVM compiler with explicitly named common sources (no Android SDK claim)")
  if cli:
   db=init_graph(root,k,"kotlin-source-set-declaration");depend(db,"src/commonMain/kotlin/app/Platform.kt","PlatformContext","src/commonMain/kotlin/app/Db.kt")
   row["relations"]=relations(db,"kotlin-source-set-declaration");assert len(row["relations"])==1
  rows.append(row)
  k="5738";root=w/k;data=fx[k];j=compile_java(root,data);assert "JsonScope.EMPTY_DOCUMENT:true" in j and "Reader.helper:false" in j,j
  row=dict(case=k,compiler="javac Trees.getElement",symbols=j.splitlines())
  if cli:
   basis="java-static-value-declaration";db=init_graph(root,k,basis);assert len(relations(db,basis))==2
   depend(db,"JsonScope.java","JsonScope","Reader.java","peek");row["relations"]=relations(db,basis)
   bad=dict(data);bad["JsonScope.java"]=bad["JsonScope.java"].replace("static final","final");compile_java(root,bad,False);query(cli,db,"sync",root);assert not relations(db,basis)
   decoy=dict(data);decoy["Reader.java"]=decoy["Reader.java"].replace("int peek()","int peek(Other JsonScope)")+"\nclass Other { int EMPTY_DOCUMENT = 7; }\n"
   assert "Other.EMPTY_DOCUMENT:false" in compile_java(root,decoy);query(cli,db,"sync",root);assert not relations(db,basis)
   put(root,data);query(cli,db,"sync",root);fresh(root,db,k)
  rows.append(row)
  k="8911";root=w/k;data=fx[k];g=compile_go(root,data);assert "API example.com/proj/codec.Core example.com/proj/codec.jsonApi true" in g,g
  row=dict(case=k,compiler="go/types",binding=g.strip())
  if cli:
   basis="go-package-interface-initializer";db=init_graph(root,k,basis)
   assert relations(db,basis)==[("codec/api.go","API","codec/json.go","jsonApi","references")]
   depend(db,"codec/json.go","jsonApi","codec/api.go","API");row["relations"]=relations(db,basis)
   bad=dict(data);bad["codec/json.go"]=bad["codec/json.go"].replace("(j jsonApi)","(j *jsonApi)")
   compile_go(root,bad,False);query(cli,db,"sync",root);assert not relations(db,basis)
   bad=dict(data);bad["codec/json.go"]=bad["codec/json.go"].replace("API = jsonApi{}","API = jsonApi{}; API = nil")
   compile_go(root,bad);query(cli,db,"sync",root);assert not relations(db,basis)
   put(root,data);query(cli,db,"sync",root);fresh(root,db,k)
  rows.append(row)
 return dict(upstream=PIN,source_sha256=hashlib.sha256(source).hexdigest(),fixtures_sha256={k:{p:hashlib.sha256(s.encode()).hexdigest()for p,s in v.items()}for k,v in fx.items()},driver_sha256=sha(__file__),compiler_probes={x:sha(H/x)for x in ('fixtures.cjs','ReadSymbol.java','types.go')},kotlin_compiler_sha256=sha(kotlin/'lib/kotlin-compiler.jar'),previous_sha256=sha(old)if old else None,candidate_sha256=sha(cli)if cli else None,preflight=preflight,compiler_only=cli is None,cases=rows)
if __name__=="__main__":
 if len(sys.argv)==4:
  up,kotlin,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(up,kotlin)
 else:
  up,kotlin,old,cli,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(up,kotlin,old,cli,os.environ.get("CW26_PREFLIGHT")=="1")
 out.write_text(json.dumps(m,indent=2)+"\n");print([(r["case"],r.get("originalCompilerRejected",False))for r in m["cases"]])
