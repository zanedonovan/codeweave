#!/usr/bin/env python3
"""Three scoped Rust resolver mutants; immutable subject and private build outputs.
Use the known Cargo 1.100 target layout and exact compiled dependency fingerprints.
Never build or mutate the shared target; compile errors and unrelated failures are not kills.
"""
import argparse,hashlib,io,json,os,re,subprocess,tarfile,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
LIMIT=250*1024**2
MUTANTS=[
    ('leak private method','associated.rs','&& allowed(method.vis, where_declared, at)','&& true',
     'examples::no_cross_crate_private_receiver_trait_shadow_arity_or_ambiguous_binding'),
    ('ignore required example features','manifest.rs','if !ungated || row.contains_key("crate-type")','if row.contains_key("crate-type")',
     'examples::file_and_directory_examples_bind_the_reexported_owner_not_a_namesake'),
    ('ignore compiler-owned implementation parent','associated.rs','&& source_chain(map, where_declared)','&& !map.covered.contains(file)',
     'examples::compiler_owned_example_reexport_type_or_implementation_blocks_native_member'),
]
def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def single(values):
    seq=list(values)
    if len(seq)!=1:raise RuntimeError('missing or ambiguous exact compiled artifact: '+str(seq)[:380])
    return seq[0]
def metadata(target):
    cache=target/'debug/build';test=single(cache.glob('cg-indexer/*/fingerprint/test-integration-test-rust_modules.json'))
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
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('repository',type=Path);p.add_argument('revision');p.add_argument('target',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    cache,libdeps,testdeps,cachehash=metadata(a.target.resolve());repo=a.repository.resolve()
    gitsha=subprocess.check_output(['git','-C',repo,'rev-parse',a.revision+'^{commit}']).decode().strip()
    inputs=['crates/indexer','crates/core/src/lib.rs','crates/core/src/query.rs','crates/core/src/graph.rs']
    byts=subprocess.check_output(['git','-C',repo,'archive',gitsha,*inputs]);rows=[]
    with tempfile.TemporaryDirectory() as w:
        w=Path(w)
        with tarfile.open(fileobj=io.BytesIO(byts))as arc:arc.extractall(w,filter='data')
        root=w/'crates/indexer';out=w/'out';out.mkdir()
        common=['rustc','--edition=2021','-C','debuginfo=0','-C','strip=debuginfo','--cap-lints','allow',*cache]
        env={**os.environ,'TMPDIR':str(out),'CARGO_MANIFEST_DIR':str(root)}
        for fault in [None,*MUTANTS]:
            lib=out/'libcg_indexer.rlib';test=out/'rust_modules'
            if fault:
                name,file,old,new,expected=fault;path=root/'src/rust_modules'/file;src=path.read_text()
                if src.count(old)!=1:raise ValueError('mutation source drift: '+name)
                path.write_text(src.replace(old,new))
            else:name='unchanged private build';expected='';path=root/'src/lib.rs'
            subprocess.run([*common,'--crate-name','cg_indexer','--crate-type=rlib','src/lib.rs','-o',lib,*libdeps],cwd=root,env=env,check=True)
            subprocess.run([*common,'--test','tests/rust_modules.rs','-o',test,*testdeps(lib)],cwd=root,env=env,check=True)
            r=subprocess.run([test,'--test-threads=1'],cwd=root,timeout=40,capture_output=True,text=True)
            bad=re.findall(r'^test (\S+) \.\.\. FAILED$',r.stdout,re.M)
            if (not fault and (r.returncode or '14 passed;' not in r.stdout)) or (fault and (r.returncode==0 or expected not in bad)):
                raise RuntimeError(name+': '+(r.stdout+r.stderr)[-1800:])
            used=sum(q.stat().st_blocks*512 for q in w.rglob('*') if q.is_file())
            if used>LIMIT:raise RuntimeError('isolated build exceeded storage cap')
            rows.append(dict(name=name,result='killed_expected_assertion'if fault else'passed',source_sha256=digest(path),
                             failing=bad,expected=expected,observed_allocated_bytes=used,recompiled_exe_sha256=digest(test)));print(name,bad,flush=True)
            lib.unlink();test.unlink()
            if fault:path.write_text(src)
    a.out.write_text(json.dumps(dict(source=gitsha,runner_sha256=digest(H/'mutate.py'),dependency_subject_rlib_sha256=cachehash,
                                    scope='Three exactly named static-navigation faults. Source, object files and test ELF isolated; shared dependency cache read-only. Reported allocation after linking, not transient linker peak.',results=rows),indent=2)+'\n')
if __name__=='__main__':main()
