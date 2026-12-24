"""Three predeclared Java compiler-provenance guard faults, one clean direct-rustc
unit baseline and one isolated compile per fault. No Cargo/build-target writes.
No runtime proof, no historical mutation credit, no compile-failure kills.
"""
import argparse,hashlib,io,json,os,re,shutil,signal,subprocess,tarfile,tempfile,time
from pathlib import Path
H=Path(__file__).resolve().parent
PRODUCT='c027f35a0a4e3f9f2e8644e2273f95a71dba5de8'
TREE='6c8a0fe0706c05e3ea4c82a8f9bb0a9d267f96c3'
FINGERPRINT='6f48884e13f50f62'
FINGERPRINT_SHA='bc5976e9328f765d2f85a454d7b54f96dcfd0870e414af217c4bbd855446224b'
GROUPED_TEST_SHA='b11b8a87169ea8c1cc2955a64e4c650771645dce36077c179425ca4f781635e4'
POST_LINK_CAP=250*1024**2
SAMPLED_CAP=600*1024**2
PLAN_SHA='d8fb7e9dd944ac7b59de1359314d6524b990c2cf09ae3117f7a0c83a6a1251e6'
SOURCE_FILES=('crates/indexer/src/lib.rs','crates/indexer/src/overlay.rs','crates/indexer/src/overlay/java_dispatch.rs','crates/indexer/src/overlay/java_dispatch/source.rs','crates/indexer/src/overlay/java_dispatch/tests.rs')
TEST_FILE=SOURCE_FILES[-1]
def sha(p):
 with Path(p).open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def digest(b):return hashlib.sha256(b).hexdigest()
def git(repo,*args):return subprocess.check_output(['git','-C',repo,*args])
def inputs(target):
 d=target/'debug/build/cg-indexer'/FINGERPRINT
 fingerprint=d/'fingerprint/test-lib-cg_indexer.json';baseline=d/'out'/('cg_indexer-'+FINGERPRINT)
 assert sha(fingerprint)==FINGERPRINT_SHA and sha(baseline)==GROUPED_TEST_SHA
 unit=json.loads(fingerprint.read_bytes());assert json.loads(unit['features'])==[] and unit['rustflags']==[]
 dirs=sorted({p.parent.resolve()for pattern in ('*.so','*.dylib','*.rlib','*.a')for p in target.rglob(pattern)})
 deps={}
 for _,name,_,identity in unit['deps']:
  found=set()
  for f in target.rglob('lib-'+name):
   raw=f.read_text()
   if len(raw)==16 and int.from_bytes(bytes.fromhex(raw),'little')==identity:
    h=f.parent.parent.name if f.parent.name=='fingerprint'else f.parent.name.rsplit('-',1)[-1]
    found.update(target.rglob('lib'+name+'-'+h+'.rlib'))
  assert len(found)==1,('missing or ambiguous locked dependency',name,len(found))
  deps[name]=found.pop().resolve()
 flags=[a for n,p in sorted(deps.items())for a in ('--extern',f'{n}={p}')]+[a for d in dirs for a in ('-Ldependency='+str(d),'-Lnative='+str(d))]
 return flags,deps,fingerprint,baseline

class Undrained(RuntimeError):
 pass

def allocated(root):
 return sum(f.stat().st_blocks*512 for f in root.rglob('*')if f.is_file())
def owned(cmd,cwd,env,timeout,logs,label,w):
 # A separate owned process group; never signal a global compiler or another
 # owner's job. Output goes to unique local logs instead of a blocking pipe.
 stdout=logs/(label+'.stdout');stderr=logs/(label+'.stderr');peak=0;samples=0;reason=None
 def group_alive(pg):
  try:os.killpg(pg,0);return True
  except ProcessLookupError:return False
 with stdout.open('xb')as so,stderr.open('xb')as se:
  p=subprocess.Popen(cmd,cwd=cwd,env=env,stdout=so,stderr=se,start_new_session=True);started=time.monotonic()
  try:
   while True:
    # Files can be replaced during compiler IO: skip a vanished entry and
    # retain every actual observation. Sampling is not a hard peak limit.
    a=0
    for f in w.rglob('*'):
     try:
      st=f.stat()
      if f.is_file():a+=st.st_blocks*512
     except FileNotFoundError:pass
    peak=max(peak,a);samples+=1
    if a>SAMPLED_CAP:reason='sampled_scratch_cap';break
    if p.poll() is not None:break
    if time.monotonic()-started>timeout:reason='timeout';break
    time.sleep(0.05)
  finally:
   if group_alive(p.pid):
    try:os.killpg(p.pid,signal.SIGTERM)
    except ProcessLookupError:pass
    limit=time.monotonic()+3
    while group_alive(p.pid) and time.monotonic()<limit:
     p.poll();time.sleep(0.05)
    if group_alive(p.pid):
     try:os.killpg(p.pid,signal.SIGKILL)
     except ProcessLookupError:pass
   try:p.wait(timeout=10)
   except subprocess.TimeoutExpired as e:raise Undrained("owned leader did not exit") from e
   limit=time.monotonic()+10
   while group_alive(p.pid) and time.monotonic()<limit:time.sleep(0.05)
   if group_alive(p.pid):raise Undrained('owned child process group not drained')
 return p.returncode,stdout.read_bytes(),stderr.read_bytes(),{'sampled_peak_private_bytes':peak,'samples':samples,'stop_reason':reason,'process_group_drained':True}

def run(repo,target,out):
 repo,target,out=(Path(p).resolve()for p in (repo,target,out));assert not out.exists()
 assert git(repo,'rev-parse',PRODUCT+'^{commit}').decode().strip()==PRODUCT and git(repo,'rev-parse',PRODUCT+'^{tree}').decode().strip()==TREE
 assert sha(H/'selected-plan.json')==PLAN_SHA==digest(git(repo,'show',PRODUCT+':verification/java_compiler_dispatch31/selected-plan.json'))
 plan=json.loads((H/'selected-plan.json').read_bytes())['faults'];assert len(plan)==3
 flags,deps,fingerprint,grouped=inputs(target)
 initial_deps={n:sha(p)for n,p in deps.items()};source_hashes={p:digest(git(repo,'show',PRODUCT+':'+p))for p in SOURCE_FILES}
 report={'subject':PRODUCT,'tree':TREE,'cargo_lock_sha256':digest(git(repo,'show',PRODUCT+':Cargo.lock')),'source_sha256':source_hashes,'plan_sha256':PLAN_SHA,'driver_sha256':sha(__file__),'fingerprint':FINGERPRINT,'fingerprint_sha256':FINGERPRINT_SHA,'grouped_original_test_binary_sha256':GROUPED_TEST_SHA,'direct_dependency_sha256':initial_deps,'rustc':subprocess.check_output(['rustc','-V'],text=True).strip(),'post_link_cap_bytes':POST_LINK_CAP,'sampled_stop_cap_bytes':SAMPLED_CAP,'measured_private_bytes_kind':'allocated file blocks; 50ms sampled during process, separate post-link bound, not a hard peak limit','scope':'Exactly three selected compiled Java authority guards; no Cargo, normal deps read-only, no full-program/historical mutation credit. Only named unchanged test assertion counts.','baselines':[],'faults':[],'terminal':False}
 logs=out.with_suffix('.logs');logs.mkdir(exist_ok=False);w=None
 try:
  with tempfile.TemporaryDirectory(prefix='cw31-java-mutants-',dir='/tmp',delete=False)as tmp:
   w=Path(tmp);archive=git(repo,'archive',PRODUCT,'crates/indexer','verification/scip_kotlin31/fixture')
   with tarfile.open(fileobj=io.BytesIO(archive))as t:t.extractall(w,filter='data')
   for p,h in source_hashes.items():assert sha(w/p)==h
   assert all((w/f['file']).read_text().count(f['old'])==1 for f in plan)
   src=w/'crates/indexer';exe=w/'indexer-tests';tmpdir=w/'compiler-temp';tmpdir.mkdir()
   env={**os.environ,'TMPDIR':str(tmpdir),'CARGO_MANIFEST_DIR':str(src),'LLVM_PROFILE_FILE':os.devnull}
   common=['rustc','--crate-name','cg_indexer','--edition=2021','-Awarnings','--test','-Cstrip=symbols','-Cdebuginfo=0','src/lib.rs',*flags,'-o',exe]
   testlines=(w/TEST_FILE).read_text().splitlines()
   def compile(label):
    rc,stdout,stderr,observed=owned(common,src,env,300,logs,label+'-compile',w)
    z={'compile_rc':rc,'compiler_stdout_sha256':digest(stdout),'compiler_stderr_sha256':digest(stderr),'compile_process':observed}
    if rc==0:
     z['binary_sha256']=sha(exe);z['measured_private_bytes']=allocated(w)
    return z
   def invoke(name,label):
    rc,stdout,stderr,observed=owned([exe,name,'--exact','--test-threads=1'],src,env,60,logs,label+'-test',w)
    return rc,stdout,stderr,observed,stdout.decode(errors='replace')
   def named_green(name,label,binary_hash):
    rc,stdout,stderr,observed,text=invoke(name,label)
    row={'test':name,'rc':rc,'stdout_sha256':digest(stdout),'stderr_sha256':digest(stderr),'binary_sha256':binary_hash,'test_process':observed}
    assert rc==0 and not observed['stop_reason'] and f'test {name} ... ok' in text and '1 passed; 0 failed' in text,('unchanged selected baseline failed',name)
    return row
   b=compile('baseline');report['baseline_compile']=b
   if b['compile_process']['stop_reason'] or b['compile_rc']!=0 or b['measured_private_bytes']>POST_LINK_CAP:raise RuntimeError('baseline compile/cap setup rejection; zero mutation credit')
   tests=list(dict.fromkeys(f['test']for f in plan))
   for name in tests:report['baselines'].append(named_green(name,'baseline-'+name.rsplit('::',1)[-1],b['binary_sha256']))
   exe.unlink()
   for f in plan:
    path=w/f['file'];before=path.read_text();assert before.count(f['old'])==1
    path.write_text(before.replace(f['old'],f['replacement'],1))
    try:
     result={'name':f['id'],'test':f['test'],'source_file':f['file'],'original_source_sha256':source_hashes[f['file']],'mutated_source_sha256':sha(path),**compile(f['id'])};report['faults'].append(result)
     if result['compile_process']['stop_reason']:result['state']='setup_'+result['compile_process']['stop_reason'];raise RuntimeError('isolated compiler stopped; no kill credit')
     if result['compile_rc']!=0:result['state']='unviable_compile';continue
     if result['measured_private_bytes']>POST_LINK_CAP:result['state']='setup_cap_rejected';raise RuntimeError('post-link cap exceeded; do not score')
     rc,stdout,stderr,observed,text=invoke(f['test'],f['id']);result.update(test_rc=rc,stdout_sha256=digest(stdout),stderr_sha256=digest(stderr),test_process=observed)
     if observed['stop_reason']:result['state']='setup_'+observed['stop_reason'];raise RuntimeError('isolated named test stopped; no kill credit')
     if rc==0:
      assert f"test {f['test']} ... ok" in text and '1 passed; 0 failed' in text
      result['state']='survived'
     else:
      hit=re.search(r'panicked at (?:[^\n]*?/)?(?:src/)?overlay/java_dispatch/tests\.rs:(\d+):(\d+):',text)
      named=re.findall(r'^test (\S+) \.\.\. FAILED$',text,re.M)
      if rc==101 and named==[f['test']] and '0 passed; 1 failed' in text and hit and f['expected_assertion']in text and 1<=int(hit[1])<=len(testlines):
       line=int(hit[1]);assert 'assert' in testlines[line-1],('unexpected assertion source',line)
       result.update(state='killed_expected_assertion',assertion={'line':line,'column':int(hit[2]),'source':testlines[line-1].strip(),'message':f['expected_assertion']})
      else:result['state']='unrelated_failure_not_killed'
     print(f['id'],result['state'],flush=True)
    except Undrained:
     report["scratch_retained_after_undrained"]=True
     raise
    finally:
     if not report.get("scratch_retained_after_undrained"):
      path.write_text(before);exe.unlink(missing_ok=True)
      assert sha(path)==source_hashes[f['file']]
   assert all(sha(w/p)==h for p,h in source_hashes.items())
   restored=compile('restored');report['restored_compile']=restored
   assert restored['compile_rc']==0 and not restored['compile_process']['stop_reason'] and restored['measured_private_bytes']<=POST_LINK_CAP
   report['restored_baselines']=[named_green(n,'restored-'+n.rsplit('::',1)[-1],restored['binary_sha256'])for n in tests];exe.unlink()
  assert initial_deps=={n:sha(p)for n,p in deps.items()} and sha(fingerprint)==FINGERPRINT_SHA and sha(grouped)==GROUPED_TEST_SHA
  report['terminal']=True;report['states']={s:sum(r.get('state')==s for r in report['faults'])for s in ('killed_expected_assertion','survived','unviable_compile','unrelated_failure_not_killed')}
 except Undrained:
  report['scratch_retained_after_undrained']=True
  raise
 finally:
  if w is not None and not report.get('scratch_retained_after_undrained'):shutil.rmtree(w)
  compiled=[report.get('baseline_compile',{}),*report['faults'],report.get('restored_compile',{})]
  report['max_measured_private_bytes']=max(r.get('measured_private_bytes',0)for r in compiled)
  process_rows=[r.get('compile_process',{})for r in compiled]+[r.get('test_process',{})for r in [*report['baselines'],*report['faults'],*report.get('restored_baselines',[])]]
  report['max_sampled_private_bytes']=max(r.get('sampled_peak_private_bytes',0)for r in process_rows)
  out.write_text(json.dumps(report,indent=2)+'\n')
 return report
if __name__=='__main__':
 p=argparse.ArgumentParser();[p.add_argument(n,type=Path)for n in ('repo','target','out')];a=p.parse_args();r=run(a.repo,a.target,a.out);print(r['states']);raise SystemExit(0 if r['terminal'] and r['states']['killed_expected_assertion']==3 else 1)
