"""Recompile three real guard mutations against unchanged native tests. Private objects only."""
import argparse, hashlib, io, json, os, re, subprocess, tarfile, tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def single(values):
    seq=list(values)
    if len(seq)!=1:raise RuntimeError('missing or ambiguous exact compiled artifact: '+str(seq)[:380])
    return seq[0]
def metadata(target,suite):
    cache=target/'debug/build';test=single(cache.glob('cg-indexer/*/fingerprint/test-integration-test-'+suite+'.json'))
    prints={}
    for path in cache.glob('*/*/fingerprint/lib-*'):
        if path.suffix=='':prints.setdefault((path.name[4:],int.from_bytes(bytes.fromhex(path.read_text()),'little')),[]).append(path)
    h=next(h for _,n,_,h in json.loads(test.read_bytes())['deps'] if n=='cg_indexer')
    idx=single(prints.get(('cg_indexer',h),[]));rlib=single((idx.parent.parent/'out').glob('libcg_indexer-*.rlib'))
    info=subprocess.check_output(['rustc','-Zls=root',rlib],text=True,env={**os.environ,'RUSTC_BOOTSTRAP':'1'})
    by_name={}
    for n,id in re.findall(r'^\d+ (\w+)-([0-9a-f]{16}) hash',info,re.M):
        libs=list(cache.glob('*/'+id+'/out/lib'+n+'-'+id+'.rlib')) or list(cache.glob('*/'+id+'/out/lib'+n+'-'+id+'.so'))
        if libs:by_name.setdefault(n,[]).extend(libs)
    def externs(fp,replacement=None):
        args=[]
        for _,n,_,h in json.loads(fp.read_bytes())['deps']:
            if n=='build_script_build':continue
            if replacement and n=='cg_indexer':a=replacement
            elif len(by_name.get(n,[]))==1:a=by_name[n][0]
            else:
                x=single(prints.get((n,h),[])).parent.parent/'out'
                a=single(list(x.glob('lib'+n+'-*.rlib')) or list(x.glob('lib'+n+'-*.so')))
            args+=['--extern',n+'='+str(a)]
        return args
    dirs=[p for p in cache.glob('*/*/out') if any(p.glob('*.rlib')) or any(p.glob('*.so'))]
    return (['-Ldependency='+str(p) for p in dirs],externs(idx.with_suffix('.json')),lambda repl:externs(test,repl),digest(rlib))
PLAN=[
 ("lua_table",None),
 ("lua_table",("ignore-lua-factory-metatable","lua_tables/constructed.rs","|| !factory(body?, ty, s)","|| false && !factory(body?, ty, s)","constructed_local_prototypes_use_exact_module_and_receiver_sites")),
 ("kotlin_package_collision",None),
 ("kotlin_package_collision",("ignore-kotlin-call-arity","receivers.rs","|| !call.is_some_and(niladic_call)","|| false && !call.is_some_and(niladic_call)","same_line_recovered_block_preserves_receiver_binding_and_rolls_back")),
 ("kotlin_package_collision",("ignore-kotlin-adjacent-binding","receivers.rs","|| !adjacent","|| false && !adjacent","same_line_recovered_block_preserves_receiver_binding_and_rolls_back")),
]
def check(repo,sha,target):
 sha=subprocess.check_output(['git','-C',repo,'rev-parse',sha+'^{commit}'],text=True).strip()
 archive=subprocess.check_output(['git','-C',repo,'archive',sha,'crates/indexer'])
 with tempfile.TemporaryDirectory() as temp:
  w=Path(temp);out=w/'out';out.mkdir()
  with tarfile.open(fileobj=io.BytesIO(archive))as t:t.extractall(w,filter='data')
  root=w/'crates/indexer';rlib=out/'libcg_indexer.rlib';test=out/'subject'
  common=['rustc','--edition=2021','-C','debuginfo=0','-C','strip=symbols','--cap-lints','allow'];env={**os.environ,'TMPDIR':str(out),'CARGO_MANIFEST_DIR':str(root)}
  rows=[]
  for suite,fault in PLAN:
   deps,idx,testdeps,base=metadata(target,suite)
   if fault:
    name,file,before,after,expected=fault;path=root/'src'/file;s=path.read_text();assert s.count(before)==1,(name,'anchor');path.write_text(s.replace(before,after))
   for flags in [['--crate-type=rlib','--crate-name','cg_indexer','src/lib.rs','-o',rlib,*idx],['--test','tests/'+suite+'.rs','-o',test,*testdeps(rlib)]]:
    subprocess.run([*common,*deps,*flags],cwd=root,env=env,check=True)
   r=subprocess.run([test,'--test-threads=1'],cwd=root,env=env,capture_output=True,text=True,timeout=60)
   fails=re.findall(r'^test (\S+) \.\.\. FAILED$',r.stdout,re.M);allocated=sum(p.stat().st_blocks*512 for p in w.rglob('*')if p.is_file())
   assert allocated<=250*1024**2,(allocated,'isolated area limit')
   if fault:
    assert r.returncode and expected in fails,(name,r.stdout[-1800:])
    label='killed_expected_assertion';path.write_text(s)
   else:
    assert not r.returncode and (str(2 if suite=='lua_table' else 3)+' passed;') in r.stdout,r.stdout;name='unchanged '+suite;label='passed'
   rows.append(dict(name=name,result=label,failed=sorted(fails),binary_sha256=digest(test),measured_private_bytes=allocated));print(name, label, flush=True)
   rlib.unlink();test.unlink()
  return dict(subject=sha,verification_sha256=digest(Path(__file__)),dependencies_from_rlib_sha256_last_suite=base,scope='Three selected receiver guards, not whole-project mutation coverage. The shared normal artifacts are opened read-only; transient linker peak not measured.',rows=rows)
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('repository',type=Path);p.add_argument('revision');p.add_argument('target',type=Path);p.add_argument('output',type=Path);a=p.parse_args()
 res=check(a.repository.resolve(),a.revision,a.target.resolve());a.output.write_text(json.dumps(res,indent=2)+'\n')
