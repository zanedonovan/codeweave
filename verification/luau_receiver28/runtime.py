"""Authenticated Luau compiler/analyzer/VM on exact inert source and authored controls."""
import hashlib,json,os,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
def sha(p):
 with open(p,"rb")as f:return hashlib.file_digest(f,"sha256").hexdigest()
def sh(s):return hashlib.sha256(s.encode()).hexdigest()
def fixtures(up):
 src=subprocess.check_output(['git','-C',up,'show',PIN+':__tests__/resolution.test.ts'])
 assert hashlib.sha256(src).hexdigest()=="ed1ba17aa8a0cf147176d820688ee300528272cd55a160c23a030c818884ec99"
 f=json.loads(subprocess.check_output(['node',H/'fixtures.cjs',up],input=src))
 return src,f
def variants(f):
 base=f["Luau (x = T.new(); x:log())"]["src"];typed=f["Luau"]["src"]
 corrected=typed.replace("local function useLogger(lg: Logger): number","local function useLogger(): number\n\tlocal lg = Logger.new()")
 both=base.replace("local function use()", "local Other = {}\nOther.__index = Other\nfunction Other.new() return setmetatable({}, Other) end\nfunction Other:log(): number return 2 end\nlocal function use()")
 return {
 "literal-1970":(base,True,"1"),
 "literal-2115-invalid-type":(typed,False,None),
 "corrected-both":(corrected,True,"1\t2"),
 "swapped":(both.replace("local lg = Logger.new()","local lg = Other.new()"),True,"2"),
 "rebound":(both.replace("return lg:log()","lg=Other.new(); return lg:log()"),True,"2"),
 "wrong-return-annotation":(base.replace("log(): number","log(): string"),False,None),
 "wrong-return-body":(base.replace("return 1 end","return \"one\" end"),False,None),
 "unsupported-factory-annotation":(base.replace("Logger.new() return","Logger.new(): any return"),True,"1"),
 "unbound-local-annotation":(base.replace("use(): number local lg = Logger.new();","use(lg: Logger): number"),False,None),
 }
def measure(up,sdk):
 src,f=fixtures(up);rows=[]
 with tempfile.TemporaryDirectory()as d:
  w=Path(d);env={**os.environ,"HOME":str(w),"CI":"1","LLVM_PROFILE_FILE":os.devnull}
  def run(*cmd):
   return subprocess.run(cmd,cwd=w,env=env,capture_output=True,text=True,timeout=60)
  for i,(name,(source,valid,runtime))in enumerate(variants(f).items()):
   path=w/f"case{i}.luau";path.write_text(source)
   analysis=run(sdk/"luau-analyze",path)
   compiled=run(sdk/"luau-compile",path)
   assert(analysis.returncode==0)==valid,(name,analysis.stdout,analysis.stderr)
   assert compiled.returncode==0,(name,compiled.stderr)
   row=dict(case=name,source_sha256=sha(path),analyzer_returncode=analysis.returncode,bytecode_compile_returncode=compiled.returncode,bytecode_sha256=hashlib.sha256(compiled.stdout.encode()).hexdigest())
   if not valid:
    diag=analysis.stdout+analysis.stderr
    if name in ("literal-2115-invalid-type","unbound-local-annotation"):assert "Unknown type 'Logger'" in diag,diag
    row["diagnostics"]=diag.replace(str(w),"<fixture-root>")
   if runtime is not None:
    driver=w/"driver.luau"
    if name=="corrected-both":
     # Luau's module loader requires a single returned value; keep the exact
     # source fixture static proof, and separately invoke its two local functions.
     assert source.endswith("return useLogger, useOther\n")
     driver.write_text(source.removesuffix("return useLogger, useOther\n")+"print(useLogger(),useOther())\n")
    else:
     driver.write_text(f'local use = require("./case{i}")\nprint(use())\n')
    executed=run(sdk/"luau",driver);assert executed.returncode==0 and executed.stdout.strip()==runtime,(name,executed.stdout,executed.stderr)
    row["vm_result"]=executed.stdout.strip();row["driver_source_sha256"]=sha(driver)
   rows.append(row);print(name,analysis.returncode,compiled.returncode,row.get("vm_result"),flush=True)
 return dict(upstream=PIN,source_sha256=hashlib.sha256(src).hexdigest(),fixture_sha256=sha(H/"fixtures.cjs"),driver_sha256=sha(__file__),sdk_binary_sha256={k:sha(sdk/k)for k in ("luau","luau-analyze","luau-compile")},cases=rows)
if __name__=="__main__":
 up,sdk,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(up,sdk);out.write_text(json.dumps(m,indent=2)+"\n")
