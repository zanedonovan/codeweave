"""Test-only P28 guard controls with exact retained compiler and runtime bytes."""
import hashlib,json,os,subprocess,sys,tempfile
from pathlib import Path
from compiler import sha,sh
H=Path(__file__).resolve().parent
LOCAL='package demo\n\nclass LocalLock {\n    fun acquire() {}\n}\n'
EXPECT='package demo\n\nexpect class Lock {\n    fun acquire()\n}\n'
USE='package app\n\nimport demo.Lock\n\nfun forward(lock: Lock) {\n    lock.acquire()\n}\n'
IMPL='src/jvmMain/kotlin/demo/impl/LocalLock.kt';ALIAS='src/jvmMain/kotlin/demo/Lock.kt'
PROVIDER=LOCAL.replace('package demo','package demo.impl');ALIAS_SOURCE='package demo\n\nimport demo.impl.LocalLock as LockImpl\n\nactual typealias Lock = LockImpl\n'
BASE={'src/commonMain/kotlin/demo/Lock.kt':EXPECT,'src/commonMain/kotlin/app/Caller.kt':USE,IMPL:PROVIDER,ALIAS:ALIAS_SOURCE}
LUAU='local Logger = {}\nLogger.__index = Logger\nfunction Logger.new() return setmetatable({}, Logger) end\nfunction Logger:log(): number return 1 end\nlocal function use(): number local lg = Logger.new(); return lg:log() end\nreturn use\n'
def kotlin_cases():return {
 'import-alias':(BASE,True,True),
 'ordinary-extra-property':({**BASE,IMPL:PROVIDER.replace('fun acquire() {}','fun acquire() {}\n    val extra = 1')},True,False),
 'conflicting-import-alias':({**BASE,'src/jvmMain/kotlin/other/LocalLock.kt':LOCAL.replace('package demo','package other'),ALIAS:ALIAS_SOURCE.replace('\n\nactual typealias','\nimport other.LocalLock as LockImpl\n\nactual typealias')},False,False),
}
def luau_cases():return {
 'base':(LUAU,True),
 'module-name-shadow':(LUAU.replace('local lg = Logger.new(); return lg:log()','local Logger = Logger.new(); return Logger:log()'),False),
 'duplicate-receiver-local':(LUAU.replace('local lg = Logger.new();','local lg = Logger.new(); local lg = Logger.new();'),False),
 'duplicate-index-assignment':(LUAU.replace('Logger.__index = Logger\n','Logger.__index = Logger\nLogger.__index = Logger\n'),False),
 'metamethod':(LUAU.replace('local function use()','function Logger:__call(): number return 1 end\nlocal function use()'),False),
}
def measure(kotlin,luau):
 sdk=json.loads((H.parent/'luau_receiver28/sdk.json').read_text());assert all(sha(luau/n)==h for n,h in sdk['executables'].items())
 rows=[]
 with tempfile.TemporaryDirectory(prefix='factory29-prior-guards-')as tmp:
  w=Path(tmp);env={**os.environ,'LLVM_PROFILE_FILE':os.devnull,'HOME':str(w),'XDG_CONFIG_HOME':str(w/'config'),'CI':'1'}
  def run(*cmd):return subprocess.run(cmd,cwd=w,env=env,capture_output=True,text=True,timeout=100)
  for i,(name,(files,accepted,wanted))in enumerate(kotlin_cases().items()):
   root=w/str(i);root.mkdir();ks=[];common=[]
   for p,s in files.items():f=root/p;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(s);ks.append(f);common.extend([f]if '/commonMain/'in p else[])
   output=root/'classes';c=run('java','-Djava.awt.headless=true','-cp',str(kotlin/'lib/*'),'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler','-kotlin-home',kotlin,'-jvm-target','17','-Xmulti-platform','-Xexpect-actual-classes','-Xcommon-sources='+','.join(map(str,common)),'-d',output,*ks);assert(c.returncode==0)==accepted,(name,c.stderr)
   row=dict(case=name,language='kotlin',source_sha256={p:sh(s)for p,s in files.items()},compiler_rc=c.returncode,graph_expected=wanted)
   if accepted:
    j=run('java','-m','jdk.jdeps/com.sun.tools.javap.Main','-c','-classpath',output,'app.CallerKt');assert j.returncode==0 and 'demo/impl/LocalLock.acquire:()V' in j.stdout,(name,j.stdout,j.stderr);row['javap_target']='demo/impl/LocalLock.acquire:()V'
   else:row['diagnostics']=c.stderr.replace(str(w),'<fixture-root>')[:1800]
   rows.append(row)
  for i,(name,(s,wanted))in enumerate(luau_cases().items()):
   root=w/f'luau{i}';root.mkdir();source=root/'guard.luau';source.write_text(s);driver=root/'driver.luau';driver.write_text('local use = require("./guard")\nprint(use())\n')
   a=run(luau/'luau-analyze',source);c=run(luau/'luau-compile',source);v=run(luau/'luau',driver);assert a.returncode==c.returncode==v.returncode==0 and v.stdout.strip()=='1',(name,a.stderr,a.stdout,c.stderr,v.stderr,v.stdout)
   rows.append(dict(case=name,language='luau',source_sha256=sh(s),analyzer_rc=a.returncode,compiler_rc=c.returncode,vm_result=v.stdout.strip(),graph_expected=wanted))
 return dict(driver_sha256=sha(__file__),kotlin_compiler_jar_sha256=sha(kotlin/'lib/kotlin-compiler.jar'),luau_sdk_binary_sha256=sdk['executables'],scope='Prior bounded guard tests only; no new original declarations or product behavior.',cases=rows)
if __name__=='__main__':
 kotlin,luau,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(kotlin,luau);out.write_text(json.dumps(m,indent=2)+'\n');print(len(m['cases']),'actual prior compiler/runtime controls')
