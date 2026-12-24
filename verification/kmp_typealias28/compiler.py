"""Real Kotlin JVM compiler + javap; no source execution, Gradle or external deps."""
import hashlib,json,os,subprocess,sys,tempfile
from pathlib import Path
from fixtures import variants
H=Path(__file__).resolve().parent
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
def sha(p):
 with open(p,"rb")as f:return hashlib.file_digest(f,"sha256").hexdigest()
def hashes(v):return {p:hashlib.sha256(s.encode()).hexdigest()for p,s in v.items()}
def measure(up,kotlin):
 source=subprocess.check_output(["git","-C",up,"show",PIN+":__tests__/extraction.test.ts"])
 assert hashlib.sha256(source).hexdigest()=="1627d502549b9ceafef84310977c4a925862ac429c689eb78621542aec84eb5a"
 selector=H.parent/"providers26/fixtures.cjs"
 originals=json.loads(subprocess.check_output(["node",selector,up],input=source))
 cases=variants();cases["original-5272"]=(originals["5272"],False,None)
 rows=[]
 with tempfile.TemporaryDirectory()as d:
  w=Path(d);home=w/"home";home.mkdir();env={**os.environ,"HOME":str(home),"XDG_CONFIG_HOME":str(home/"config"),"CI":"1","LLVM_PROFILE_FILE":os.devnull}
  def run(*cmd):return subprocess.run(cmd,cwd=w,env=env,capture_output=True,text=True,timeout=100)
  for i,(name,(data,ok,target))in enumerate(cases.items()):
   root=w/str(i);root.mkdir();out=w/(str(i)+"-classes")
   for p,s in data.items():
    f=root/p;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(s)
   common=[root/p for p in data if "/commonMain/"in p];ks=[root/p for p in data if p.endswith(".kt")]
   cmd=["java","-Djava.awt.headless=true","-cp",str(kotlin/"lib/*"),"org.jetbrains.kotlin.cli.jvm.K2JVMCompiler","-kotlin-home",str(kotlin),"-jvm-target","17","-Xmulti-platform","-Xexpect-actual-classes","-Xcommon-sources="+",".join(map(str,common)),"-d",out,*ks]
   result=run(*cmd);assert (result.returncode==0)==ok,(name,result.stdout,result.stderr)
   row=dict(case=name,source_sha256=hashes(data),compiled=ok,returncode=result.returncode)
   if ok:
    b=run("java","-m","jdk.jdeps/com.sun.tools.javap.Main","-classpath",out,"-c","app.CallerKt");assert b.returncode==0,b.stderr
    witness=target.replace(".","/")+".acquire:()V"
    assert witness in b.stdout,(name,b.stdout)
    assert not (out/"demo/Lock.class").exists()
    row["javap"]=witness
   else:
    combined=result.stdout+result.stderr
    assert "error:" in combined
    if name=="original-5272":assert "acquire" in combined,combined
    row["diagnostics"]=combined.replace(str(w),"<fixture-root>")
   rows.append(row);print(name,"compiled"if ok else"compiler rejected",flush=True)
 return dict(upstream=PIN,source_sha256=hashlib.sha256(source).hexdigest(),compiler_jar_sha256=sha(kotlin/"lib/kotlin-compiler.jar"),driver_sha256=sha(__file__),fixture_sha256=sha(H/"fixtures.py"),original_selector_sha256=sha(selector),cases=rows)
if __name__=="__main__":
 up,kotlin,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(up,kotlin);out.write_text(json.dumps(m,indent=2)+"\n")
