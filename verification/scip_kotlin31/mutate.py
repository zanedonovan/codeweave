"""Five predeclared actual compiling Kotlin exact source guards, on isolated
source with exact previously built ordinary dependency fingerprints. No Cargo,
shared target writes, or credit for compile/setup failures or timeouts.
"""
import contextlib,hashlib,io,json,os,re,shutil,signal,subprocess,sys,tarfile,tempfile,time
from pathlib import Path
H=Path(__file__).resolve().parent
REV='c027f35a0a4e3f9f2e8644e2273f95a71dba5de8';TREE='6c8a0fe0706c05e3ea4c82a8f9bb0a9d267f96c3';UNIT='6f48884e13f50f62';MARK='bc5976e9328f765d2f85a454d7b54f96dcfd0870e414af217c4bbd855446224b';NATIVE='b11b8a87169ea8c1cc2955a64e4c650771645dce36077c179425ca4f781635e4';GROUP='5065fab72cce58166610c8a78bb58d936201339316d2cb8f8fdb10d246295e10';CAP=600*1024**2
K='overlay::kotlin_names::tests::';DECL=K+'exact_kotlin_declarations_owner_terminal_and_canonical_collision';CALL=K+'explicit_kotlin_call_exact_terminal_and_containing_owner';SHIFT=K+'kotlin_overlay_role1_shift_import_precedence_and_unknown_unicode';MIXED=K+'kotlin_mixed_unpublished_competing_java_claim_still_vetoes_key'
PLAN=[
 ('allow-kotlin-enclosing-definition-fallback','overlay.rs','if o.roles & 1 != 0 {\n                if let Some(kotlin) = &kotlin {','if o.roles & 1 != 0 {\n                if let Some(kotlin) = kotlin.as_ref().filter(|_| false) {',SHIFT),
 ('ignore-kotlin-exact-source-owner','overlay/kotlin_names.rs','.strip_prefix(d.raw_name.as_str())?;','.rsplit_once(name)?.1;',DECL),
 ('ignore-kotlin-complete-source-collision','overlay/kotlin_names.rs','(all.get(&g) == Some(&n)).then_some(g)','true.then_some(g)',DECL),
 ('ignore-kotlin-source-caller-identity','overlay/kotlin_names.rs','self.calls.get(&span).is_some_and(|owner| owner == caller)','self.calls.contains_key(&span)',CALL),
 ('ignore-kotlin-mixed-conflicting-admitted-key','overlay/kotlin_names.rs','for (id, symbols) in pins {\n            for symbol in symbols {','for (id, symbols) in pins {\n            if symbols.len() != 1 { continue; }\n            for symbol in symbols {',MIXED),
]
def sha(p):
 with Path(p).open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def git(r,*a):return subprocess.check_output(['git','-C',str(r),*a],text=True).strip()
def inputs(target,log):
 marker=target/'debug/build/cg-indexer'/UNIT/'fingerprint/test-lib-cg_indexer.json';exe=target/'debug/build/cg-indexer'/UNIT/'out'/('cg_indexer-'+UNIT);assert sha(marker)==MARK and sha(exe)==NATIVE and sha(log)==GROUP
 raw=log.read_text();assert str(exe)in raw and '106 passed; 0 failed' in raw
 for n in {p[-1]for p in PLAN}:assert f'test {n} ... ok'in raw
 unit=json.loads(marker.read_bytes());assert json.loads(unit['features'])==[] and len(unit['deps'])==17
 deps={}
 for _,name,_,identity in unit['deps']:
  paths=set()
  for f in target.rglob('lib-'+name):
   if not f.is_file():continue
   s=f.read_text()
   if len(s)==16 and int.from_bytes(bytes.fromhex(s),'little')==identity:
    h=f.parent.parent.name if f.parent.name=='fingerprint'else f.parent.name.rsplit('-',1)[-1]
    paths.update(target.rglob('lib'+name+'-'+h+'.rlib'))
  assert len(paths)==1,('missing/ambiguous matched direct dependency',name);deps[name]=paths.pop().resolve()
 dirs=sorted({p.parent.resolve()for pattern in ('*.so','*.dylib','*.rlib','*.a')for p in target.rglob(pattern)})
 natives={}
 for p in target.rglob('*.a'):
  h=sha(p);assert natives.setdefault(p.name,h)==h,('ambiguous native archive basename',p.name)
 flags=[a for name,p in sorted(deps.items())for a in ('--extern',f'{name}={p}')]+[a for d in dirs for a in ('-Ldependency='+str(d),'-Lnative='+str(d))]
 return flags,{name:sha(p)for name,p in deps.items()},natives

def physical(root):
 seen=set();size=0
 for base,ds,fs in os.walk(root,followlinks=False):
  for name in fs:
   p=Path(base)/name
   try:s=p.lstat()
   except FileNotFoundError:continue
   k=s.st_dev,s.st_ino
   if k not in seen:seen.add(k);size+=s.st_blocks*512
 return size

def main():
 root,target,group,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);assert git(root,'rev-parse',REV+'^{tree}')==TREE and git(root,'diff','--name-only',REV,'HEAD','--','crates','Cargo.toml','Cargo.lock')==''
 assert not out.exists()and shutil.disk_usage('/tmp').free>=3_000_000_000 and shutil.disk_usage(out.parent).free>=700_000_000
 flags,deps,natives=inputs(target,group);assert len(deps)==17
 # Physical selected Rust compiler, same locked installed toolchain as the
 # original ordinary native group. Read exact dependency artifacts only.
 rustc=Path(subprocess.check_output(['rustup','which','rustc'],text=True).strip()).resolve();assert rustc.is_file();version=subprocess.check_output([rustc,'-V'],text=True).strip()
 logroot=out.with_suffix('');assert not logroot.exists();logroot.mkdir(mode=0o700)
 receipt={'product_commit':REV,'product_tree':TREE,'toolchain':version,'rustc_sha256':sha(rustc),'actual_combined_native_log_sha256':GROUP,'actual_combined_native_binary_sha256':NATIVE,'matched_test_fingerprint_sha256':MARK,'locked_direct_dependency_sha256':deps,'native_archive_basename_sha256':natives,'cargo_lock_sha256':hashlib.sha256(subprocess.check_output(['git','-C',root,'show',REV+':Cargo.lock'])).hexdigest(),'script_sha256':sha(__file__),'scratch_sampled_cap_bytes':CAP,'baselines':[],'mutations':[],'restored':[],'scope':'Five separate predeclared compiling Kotlin source guard faults, exact immutable product and already built ordinary dependency fingerprints. No full-program mutation score, no historical raw count or credit for failed compile/setup/timeout.'}
 def progress():
  (logroot/'progress.json').write_text(json.dumps(receipt,indent=2)+'\n')
 unsafe_groups=set()
 @contextlib.contextmanager
 def scratch():
  t=Path(tempfile.mkdtemp(prefix='cw-kotlin31-mut-',dir='/tmp'))
  try:yield t
  finally:
   if not unsafe_groups:shutil.rmtree(t)
   else:print('Owned subprocess not confirmed drained; preserve private scratch and do not retry',flush=True)
 with scratch()as t:
  archive=subprocess.check_output(['git','-C',root,'archive',REV,'crates/indexer/src','verification/scip_kotlin31/fixture']);
  with tarfile.open(fileobj=io.BytesIO(archive))as a:a.extractall(t,filter='data')
  src=t/'crates/indexer/src';exe=t/'indexer-tests';tmp=t/'tmp';tmp.mkdir();env={**os.environ,'LLVM_PROFILE_FILE':os.devnull,'TMPDIR':str(tmp)}
  sources={name:sha(src/name)for _,name,*_ in PLAN};receipt['source_sha256']=sources;receipt['fixture_sha256']={str(p.relative_to(t/'verification/scip_kotlin31/fixture')):sha(p)for p in (t/'verification/scip_kotlin31/fixture').rglob('*.kt')};progress()
  def child(cmd,label,seconds):
   output=logroot/(label+'.log');peak=physical(t);hold=None
   with output.open('xb')as f:
    p=subprocess.Popen([str(x)for x in cmd],cwd=t,stdout=f,stderr=subprocess.STDOUT,env=env,start_new_session=True);unsafe_groups.add(p.pid);started=time.monotonic()
    while p.poll()is None:
     peak=max(peak,physical(t))
     if peak>CAP or shutil.disk_usage('/tmp').free<1_100_000_000:hold='scratch cap or free-space guard';break
     if time.monotonic()-started>seconds:hold='timeout';break
     time.sleep(.15)
    if hold:
     try:os.killpg(p.pid,signal.SIGTERM)
     except ProcessLookupError:pass
     try:p.wait(timeout=8)
     except subprocess.TimeoutExpired:
      try:os.killpg(p.pid,signal.SIGKILL)
      except ProcessLookupError:pass
      p.wait(timeout=12)
    else:p.wait()
    # Ensure no live member of this exact owned session/group before source
    # restoration, scratch removal, or another compile. Never signal others.
    def active():
     for stat in Path('/proc').glob('[0-9]*/stat'):
      try:v=stat.read_text().rsplit(')',1)[1].split()
      except (OSError,IndexError):continue
      if len(v)>3 and v[0]!='Z'and int(v[2])==int(v[3])==p.pid:return True
     return False
    if active():
     hold=hold or 'unexpected owned child remained'
     try:os.killpg(p.pid,signal.SIGKILL)
     except ProcessLookupError:pass
     end=time.monotonic()+12
     while active()and time.monotonic()<end:time.sleep(.1)
    assert not active(),'owned process group did not drain'
    unsafe_groups.remove(p.pid)
    f.flush();os.fsync(f.fileno())
   peak=max(peak,physical(t));hold=hold or ('scratch cap'if peak>CAP else None)
   return dict(actual_child_exit=p.returncode,log_sha256=sha(output),scratch_peak_bytes=peak,hold=hold,owned_group_drained=True),output.read_text(errors='replace')
  def compile(label):
   assert not exe.exists()
   state,raw=child([rustc,'--crate-name','cg_indexer','--edition=2021','-Awarnings','--test','-Cstrip=symbols','-Cdebuginfo=0',src/'lib.rs',*flags,'-o',exe],label,240)
   if state['actual_child_exit']==0 and not state['hold']and exe.is_file():state['binary_sha256']=sha(exe)
   return state
  def ok_compile(s):return s['actual_child_exit']==0 and not s['hold']and 'binary_sha256'in s
  def run(name,label):return child([exe,name,'--exact'],label,60)
  def green(s,raw,name):return s['actual_child_exit']==0 and not s['hold']and f'test {name} ... ok'in raw and '1 passed; 0 failed'in raw
  def killed(s,raw,name):return s['actual_child_exit']==101 and not s['hold']and f'test {name} ... FAILED'in raw and '0 passed; 1 failed'in raw and 'panicked at'in raw
  names=list(dict.fromkeys(x[-1]for x in PLAN));s=compile('compile-baseline');receipt['baseline_compile']=s;progress();assert ok_compile(s),'baseline compile not successful; no mutation credit'
  for i,name in enumerate(names):
   state,raw=run(name,f'baseline-{i}');receipt['baselines'].append(dict(test=name,**state));progress();assert green(state,raw,name),'named baseline failed'
  exe.unlink()
  for i,(title,file,before,after,name)in enumerate(PLAN):
   p=src/file;original=p.read_bytes();mode=p.stat().st_mode;old=before.encode();replacement=after.encode();assert original.count(old)==1 and sha(p)==sources[file],(title,'exact original mutation anchor')
   row={'name':title,'test':name,'source_before_sha256':sha(p)}
   try:
    p.write_bytes(original.replace(old,replacement));row['changed_source_sha256']=sha(p);s=compile(f'compile-mutant-{i}');row['compile']=s
    if ok_compile(s):
     rs,raw=run(name,f'mutant-{i}');row['run']=rs;row['outcome']='killed'if killed(rs,raw,name)else 'survived'if green(rs,raw,name)else 'unviable_or_timeout'
    else:row['outcome']='compile_or_setup_rejected'
   finally:
    assert not unsafe_groups,'owned subprocess remains; preserve scratch until safe restore'
    p.write_bytes(original);assert p.stat().st_mode==mode and sha(p)==sources[file];row['restored_source_sha256']=sha(p)
    if exe.exists():exe.unlink()
   receipt['mutations'].append(row);progress();print(title,row['outcome'],flush=True)
   if row['compile'].get('hold')or row.get('run',{}).get('hold'):break
  # Only on complete drained sequence, recompile the pristine source and run
  # each unique actual named baseline again; no mutation is treated as restored
  # merely because source bytes returned to their original content.
  if len(receipt['mutations'])==len(PLAN) and all(not row['compile'].get('hold')and not row.get('run',{}).get('hold')for row in receipt['mutations']):
   assert all(sha(src/n)==h for n,h in sources.items());s=compile('compile-restored');receipt['restored_compile']=s;progress();assert ok_compile(s),'restored compile rejected'
   for i,name in enumerate(names):
    state,raw=run(name,f'restored-{i}');receipt['restored'].append(dict(test=name,**state));progress();assert green(state,raw,name),'restored named baseline failed'
 receipt['actual_selected_kills']=sum(x['outcome']=='killed'for x in receipt['mutations']);receipt['all_restored_named_green']=len(receipt['restored'])==len(names);out.write_text(json.dumps(receipt,indent=2)+'\n');print('Actual separate Kotlin selected',receipt['actual_selected_kills'],'/',len(PLAN),flush=True);assert receipt['actual_selected_kills']==5 and receipt['all_restored_named_green']
if __name__=='__main__':main()
