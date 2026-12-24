"""Actual checker, emit and official v4 controlled runtime, never user programs."""
import hashlib,json,os,subprocess,sys,tempfile
from pathlib import Path
from baseline import fixture,sha,sh,PIN
from controls import cases
H=Path(__file__).resolve().parent
DRIVER='''const assert=require('node:assert/strict');
const {useStore}=require('./out/store.js');
const {loginFlow,hardReset}=require(CALLER);
(async()=>{let changes=0,other=0;useStore.subscribe(()=>changes++);const before=useStore.getState().reset;
if(DECOY){require('./out/decoy.js').otherStore.subscribe(()=>other++)}
await loginFlow();const login=changes;hardReset();
console.log(JSON.stringify({login,hardReset:changes-login,other,resetReplaced:before!==useStore.getState().reset}));})().catch(err=>{console.error(err);process.exit(1)});
'''
EXPECT={'ordinary':{'login':1,'hardReset':1,'other':0,'resetReplaced':False},'decoy':{'login':1,'hardReset':1,'other':0,'resetReplaced':False},'nested':{'login':1,'hardReset':1,'other':0,'resetReplaced':False},'login-zero':{'login':0,'hardReset':1,'other':0,'resetReplaced':False},'replace':{'login':1,'hardReset':1,'other':0,'resetReplaced':True},'getter-replace':{'login':1,'hardReset':0,'other':0,'resetReplaced':True}}
def measure(up,sdk,attestation):
 info=json.loads(attestation.read_text());assert info['sdk_version']=='zustand@4.5.7'
 rows=[];fx=fixture(up);tslib=up/'node_modules/typescript/lib/typescript.js'
 with tempfile.TemporaryDirectory(prefix='zustand30-compiler-')as tmp:
  w=Path(tmp);env={**os.environ,'NODE_ENV':'production','NODE_OPTIONS':'','NODE_PATH':'','LLVM_PROFILE_FILE':os.devnull,'GIT_CONFIG_NOSYSTEM':'1'}
  for i,(name,(data,accepted,wanted,runtime))in enumerate(cases(up).items()):
   p=w/str(i);p.mkdir();(p/'node_modules').symlink_to(sdk/'node_modules',target_is_directory=True)
   for f,s in data.items():x=p/f;x.parent.mkdir(exist_ok=True,parents=True);x.write_text(s)
   r=subprocess.run(['node',H/'check.cjs',p,up,sdk],input=json.dumps([f for f in data if f.endswith('.ts')]),text=True,cwd=p,env=env,capture_output=True,timeout=80);assert r.returncode==0,(name,r.stderr)
   checker=json.loads(r.stdout);assert(not checker['diagnostics'])==accepted,(name,checker['diagnostics']);assert checker['version']=='5.9.3'
   row=dict(case=name,source_sha256={f:sh(s)for f,s in data.items()},accepted=accepted,wanted=list(wanted),compiler=checker)
   if name=='original-140':
    cs=checker['calls'];assert any(x['expression']=='create'and 'node_modules/zustand/'in x['declarationFile']for x in cs),cs
    for file,expression,action in [('caller.ts','fetchUser','fetchUser'),('caller.ts','useStore.getState().reset','reset'),('store.ts','get().reset','reset')]:
     found=[x for x in cs if x['file']==file and x['expression']==expression];assert len(found)==1 and found[0]['declarationFile']=='store.ts'and found[0]['declarationName']==action,(expression,found)
   if accepted:
    assert runtime in EXPECT;driver=DRIVER.replace('CALLER',json.dumps('./out/nested/caller.js'if runtime=='nested'else'./out/caller.js')).replace('DECOY','true'if runtime=='decoy'else'false');file=p/'driver.cjs';file.write_text(driver)
    observed=subprocess.run(['node',file],cwd=p,env=env,capture_output=True,text=True,timeout=30);assert observed.returncode==0,(name,observed.stderr);actual=json.loads(observed.stdout);assert actual==EXPECT[runtime],(name,actual,EXPECT[runtime]);row['runtime']=actual;row['driver_sha256']=sh(driver)
   rows.append(row);print(name,'actual compiler accepted'if accepted else'actual compiler rejected',row.get('runtime'),flush=True)
 return dict(upstream=PIN,source_sha256=fx['source_sha256'],fixture_selector_sha256=sha(H/'fixtures.cjs'),controls_sha256=sha(H/'controls.py'),driver_sha256=sha(__file__),checker_sha256=sha(H/'check.cjs'),typescript_sha256=sha(tslib),sdk_receipt_sha256=sha(attestation),cases=rows)
if __name__=='__main__':
 up,sdk,attest,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(up,sdk,attest);out.write_text(json.dumps(m,indent=2)+'\n')
