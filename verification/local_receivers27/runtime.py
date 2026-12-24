"""Actual inert pinned Ruby/Dart executions. No application scripts, package installs or network."""
import hashlib, json, os, subprocess, sys, tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
def sha(p):
 with open(p,"rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def measure(up,ruby,dart):
 source=subprocess.check_output(["git","-C",up,"show",PIN+":__tests__/resolution.test.ts"])
 assert hashlib.sha256(source).hexdigest()=="ed1ba17aa8a0cf147176d820688ee300528272cd55a160c23a030c818884ec99"
 fx=json.loads(subprocess.check_output(["node",H/"fixtures.cjs",up],input=source));rows=[]
 with tempfile.TemporaryDirectory()as d:
  w=Path(d);home=w/"home";home.mkdir()
  env={**os.environ,"HOME":str(home),"PUB_CACHE":str(home/"pub"),"XDG_CONFIG_HOME":str(home/"config"),"CI":"1","DART_SUPPRESS_ANALYTICS":"1","RUBYOPT":"--disable-gems","LLVM_PROFILE_FILE":os.devnull}
  def run(*cmd,ok=True):
   r=subprocess.run(cmd,cwd=w,env=env,capture_output=True,text=True,timeout=90)
   assert (r.returncode==0)==ok,(cmd,r.stdout,r.stderr)
   return (r.stdout+r.stderr).strip()
  rv=run(ruby,"--disable-gems","-v");dv=run(dart,"--version")
  assert rv.startswith("ruby 3.4.8 ") and "Dart SDK version: 3.7.2" in dv
  for k,v in fx.items():
   root=w/(str(v["origin"]));root.mkdir();fixture=root/v["file"];fixture.write_text(v["src"])
   row=dict(case=k,line=v["line"],origin=v["origin"],sha256=sha(fixture))
   if v["file"].endswith(".rb"):
    call="run" if k=="Ruby literal"else"use"
    # Trace the actual fixture method entry, not an asserted class-name string.
    driver=root/"driver.rb"
    driver.write_text("load ARGV.fetch(0)\nseen=[]\nt=TracePoint.new(:call){|e| seen << [e.defined_class.to_s,e.lineno] if e.method_id==:log}\nv=t.enable{"+call+"}\nputs [v,seen].inspect\n")
    actual=run(ruby,"--disable-gems","-c",fixture);assert actual=="Syntax OK",actual
    actual=run(ruby,"--disable-gems",driver,fixture);assert actual=="[1, [[\"Logger\", 2]]]",actual
    row.update(compiler="ruby -c and TracePoint",observed=actual)
    # A real class method overriding .new can return a different declared class.
    fixture.write_text(v["src"].replace("class Logger\n","class Other\n  def log; 2; end\nend\nclass Logger\n  def self.new; Other.new; end\n"))
    control=run(ruby,"--disable-gems",driver,fixture);assert control=='[2, [["Other", 2]]]',control
    row["customConstructorControl"]=control;row["customConstructorSha256"]=sha(fixture)
    # A later local write, not the original initializer, supplies the receiver.
    fixture.write_text("class Other\n  def log; 2; end\nend\n"+v["src"].replace("  lg.log","  lg = Other.new\n  lg.log"))
    control=run(ruby,"--disable-gems",driver,fixture);assert control=='[2, [["Other", 2]]]',control
    row["rebindControl"]=control;row["rebindSha256"]=sha(fixture)
   else:
    typed=k=="Dart (T f(U x))"
    driver=root/"driver.dart"
    driver.write_text("import 'svc.dart';\nvoid main() { print("+("useIt(Logger())); print(useOther(Other())" if typed else "use()")+"); }\n")
    # Compile a separate inert entry point importing the untouched source.
    binary=root/"actual.dill"
    run(dart,"compile","kernel","-o",binary,driver)
    actual=run(dart,"--disable-dart-dev",binary);assert actual==("1\n2"if typed else"1"),actual
    row.update(compiler="dart compile kernel and Dart VM",observed=actual)
    if typed:
     # Change the declared parameter type; the same spelling now binds Other.
     fixture.write_text(v["src"].replace("useIt(Logger lg)","useIt(Other lg)"))
     driver.write_text("import 'svc.dart';\nvoid main() { print(useIt(Other())); print(useOther(Other())); }\n")
     run(dart,"compile","kernel","-o",binary,driver)
     control=run(dart,"--disable-dart-dev",binary);assert control=="2\n2",control
     row["declaredTypeChangedControl"]=control;row["declaredTypeChangedSha256"]=sha(fixture)
     fixture.write_text(v["src"].replace("Logger lg","Logger? lg"))
     bad=run(dart,"compile","kernel","-o",binary,driver,ok=False)
     assert "nullable" in bad.lower()or "potentially null" in bad.lower(),bad
     row["nullableControlRejected"]=True;row["nullableSourceSha256"]=sha(fixture)
    else:
     fixture.write_text(v["src"].replace("var lg = Logger();","var lg = Logger(); lg = Other();")+"\nclass Other { int log() { return 2; } }\n")
     bad=run(dart,"compile","kernel","-o",binary,driver,ok=False);assert "can't be assigned" in bad,bad
     row["incompatibleRebindRejected"]=True;row["incompatibleRebindSha256"]=sha(fixture)
     fixture.write_text(v["src"].replace("var lg = Logger()","var lg = Logger(7)"))
     bad=run(dart,"compile","kernel","-o",binary,driver,ok=False)
     assert "positional arguments" in bad,bad
     row["wrongConstructorArityRejected"]=True;row["wrongConstructorAritySha256"]=sha(fixture)
     fixture.write_text(v["src"].replace("return lg.log();","return Other.log();")+"\nclass Other { static int log() { return 2; } }\n")
     run(dart,"compile","kernel","-o",binary,driver)
     control=run(dart,"--disable-dart-dev",binary);assert control=="2",control
     row["differentReceiverControl"]=control;row["differentReceiverSha256"]=sha(fixture)
     fixture.write_text(v["src"].replace("int log()","int log<T>()"))
     run(dart,"compile","kernel","-o",binary,driver)
     control=run(dart,"--disable-dart-dev",binary);assert control=="1",control
     row["genericMethodControl"]=control;row["genericMethodSha256"]=sha(fixture)
   rows.append(row)
 return dict(upstream=PIN,source_sha256=hashlib.sha256(source).hexdigest(),selector_sha256=sha(H/"fixtures.cjs"),driver_sha256=sha(__file__),ruby_sha256=sha(ruby),dart_sha256=sha(dart),ruby_version=rv,dart_version=dv,cases=rows)
if __name__=="__main__":
 up,ruby,dart,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(up,ruby,dart);out.write_text(json.dumps(m,indent=2)+"\n");print([(r["case"],r["observed"])for r in m["cases"]])
