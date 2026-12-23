"""Compile selected mutations on private source copies; no product/database/shared-build changes."""
import hashlib,importlib.util,json,shutil,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
S=H.parent/'framework_route_bodies/mutate.py';sp=importlib.util.spec_from_file_location('mut',S);m=importlib.util.module_from_spec(sp);sp.loader.exec_module(m)
F=[
 ('conflicting-relative-candidates-first','overlay/covered_imports.rs','matches.next().is_none().then_some(one.as_ref()).flatten()','one.as_ref()','lib','overlay::covered_imports::tests::exact_source_coordinates_static_only_and_ambiguous_destinations'),
 ('re-export-as-static-import','overlay/covered_imports.rs','n.kind() == "import_statement"','matches!(n.kind(),"import_statement"|"export_statement")','lib','overlay::covered_imports::tests::exact_source_coordinates_static_only_and_ambiguous_destinations'),
 ('retain-legacy-RK-prefix','native_mobile/legacy.rs','v.strip_prefix("RK")','v.strip_prefix("UNMATCHED_RK")','integration','actual_legacy_bridge_names_drop_one_prefix_for_explicit_and_default_without_name_join'),
 ('ignore-prefix-SDK-version','native_mobile.rs','&& !self.contexts[*path].prefix_073','&& false','integration','actual_legacy_bridge_names_drop_one_prefix_for_explicit_and_default_without_name_join'),
]
def run(root,target):
    deps,libs=m.dependencies(target,'native_mobile');ext=[arg for name,path in sorted(deps.items()) for arg in ['--extern',f'{name}={path}']]
    args=['rustc','--edition=2021','-Awarnings','-Cstrip=symbols','-Cdebuginfo=0','-Ccodegen-units=16'];records=[]
    suite=root/'crates/indexer/tests/native_mobile.rs'
    with tempfile.TemporaryDirectory()as td:
        w=Path(td);src=w/'src';shutil.copytree(root/'crates/indexer/src',src);exe=w/'tests';lib=w/'libcg_indexer.rlib'
        def compile(a):
            p=subprocess.run(a,capture_output=True,timeout=240)
            if p.returncode:raise RuntimeError(p.stderr.decode()[-1500:])
        for mode in ('lib','integration'):
            for fault in [None]+[v for v in F if v[4]==mode]:
                if fault:
                    label,rel,old,new,_,name=fault;dest=src/rel;raw=dest.read_text()
                    if raw.count(old)!=1:raise RuntimeError('moved anchor '+label)
                    dest.write_text(raw.replace(old,new))
                if mode=='lib':compile(args+['--crate-name','cg_indexer','--test',src/'lib.rs',*ext,*libs,'-o',exe])
                else:
                    compile(args+['--crate-name','cg_indexer','--crate-type=rlib',src/'lib.rs',*ext,*libs,'-o',lib])
                    compile(args+['--test',suite,'--extern',f'cg_indexer={lib}',*ext,*libs,'-o',exe]);lib.unlink()
                sz=sum(f.stat().st_size for f in w.rglob('*')if f.is_file());assert sz<250*1024**2
                t=subprocess.run([exe,*([name,'--exact']if fault else ['overlay::covered_imports::']if mode=='lib'else[])],capture_output=True,timeout=90,text=True)
                if fault:
                    killed=t.returncode!=0 and f'test {name} ... FAILED'in t.stdout and '0 passed; 1 failed'in t.stdout
                    if t.returncode and not killed:raise RuntimeError(t.stdout[-900:])
                    records.append(dict(name=label,test=name,state='killed'if killed else'survived',binary_sha256=m.digest(exe)));dest.write_text(raw)
                else:
                    count=2 if mode=='lib'else 7;assert not t.returncode and f'{count} passed; 0 failed'in t.stdout
                    records.append(dict(baseline=mode,tests=count,binary_sha256=m.digest(exe)))
                print(records[-1],flush=True);exe.unlink()
    return dict(toolchain=subprocess.check_output(['rustc','-V'],text=True).strip(),scope='Four named compiling mutations, not exhaustive.',source_sha256={f:m.digest(root/'crates/indexer/src'/f)for f in sorted({v[1] for v in F})},test_sha256=m.digest(suite),script_sha256=m.digest(Path(__file__)),support_sha256=m.digest(S),records=records)
if __name__=='__main__':
    root,target,out=map(lambda x:Path(x).resolve(),sys.argv[1:]);o=run(root,target);out.write_text(json.dumps(o,indent=2)+'\n');assert all(r.get('state','killed')=='killed'for r in o['records'])
