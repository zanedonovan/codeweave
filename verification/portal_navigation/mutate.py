"""Recompile the actual core source and its tests against Cargo's selected dependencies."""
import argparse,hashlib,io,json,subprocess,tarfile,tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
FAULTS=[
 ('collapse-separated-roots','portal/navigation.rs','roots.truncate(ROOTS);','roots.truncate(1);','portal::navigation::tests::exact_roots_group_observed_sites_and_pin_expansion'),
 ('count-provenance-twice','portal/navigation.rs','let complete=w.keys().filter(|(l,c)|l.is_some_and(|n|n>0)&&c.is_some()).count();','let complete=w.iter().filter(|((l,c),_)|l.is_some_and(|n|n>0)&&c.is_some()).map(|(_,e)|e.len()).sum::<usize>();','portal::navigation::tests::exact_roots_group_observed_sites_and_pin_expansion'),
 ('exclude-before-bounded-window','portal/navigation.rs','WHERE e.repo=?1 AND e.dst=?2\n        ORDER BY','WHERE e.repo=?1 AND e.dst=?2 AND e.kind!=\'contains\'\n        ORDER BY','portal::navigation::tests::damaged_source_id_refuses_read_and_containment_rows_consume_window'),
 ('allow-unpinned-expansion','portal/sql.rs','obj.contains_key("atRevision")','true','portal::navigation::tests::exact_roots_group_observed_sites_and_pin_expansion')]
def digest(v):return hashlib.sha256(v).hexdigest()
def run(root,build,rev):
    commit=subprocess.check_output(['git','-C',root,'rev-parse',rev+'^{commit}'],text=True).strip()
    buf=subprocess.check_output(['git','-C',root,'archive',commit,'crates/core/src','crates/core/tests/support'])
    def fps(x):return list(build.glob('build/*/*/fingerprint/'+x))+list(build.glob('.fingerprint/*/'+x))
    fp,=[f for f in fps('test-lib-cg_core') if json.loads(Path(str(f)+'.json').read_text())['features']=='[]']
    args=[];linked={}
    for dep in json.loads(Path(str(fp)+'.json').read_text())['deps']:
        name=dep[1];ident=dep[-1].to_bytes(8,'little').hex()
        target,=[f for f in fps('lib-'+name) if f.read_text()==ident]
        if target.parent.name=='fingerprint':
            d=target.parent.parent;obj=d/'out'/('lib'+name+'-'+d.name+'.rlib')
        else:obj=build/'deps'/('lib'+name+'-'+target.parent.name.rsplit('-',1)[1]+'.rlib')
        if not obj.is_file():raise RuntimeError('missing selected compiled dependency '+name)
        linked[name]=obj.name;args+=['--extern',name+'='+str(obj)]
    dirs={p.parent for pattern in ('*.rlib','*.so','*.dylib') for p in build.rglob(pattern)}
    args+=['-Ldependency='+str(d) for d in sorted(dirs)]+['-Lnative='+str(d) for d in sorted({p.parent for p in build.rglob('*.a')})]
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w)
        with tarfile.open(fileobj=io.BytesIO(buf),mode='r:') as tar:tar.extractall(tmp,filter='data')
        src=tmp/'crates/core/src'
        def compile_run(test=None):
            cmd=['rustc','--edition=2021','--test','--crate-name','cg_core',*args,src/'lib.rs','-o',tmp/'tests']
            result=subprocess.run(cmd,cwd=tmp,capture_output=True,timeout=100)
            if result.returncode:raise ValueError('compiler failed (not a kill): '+result.stderr.decode()[-1500:])
            return subprocess.run([tmp/'tests',*( ['--exact',test] if test else ['portal::navigation::tests'])],cwd=tmp,capture_output=True,text=True,timeout=40)
        good=compile_run()
        if good.returncode or '4 passed; 0 failed' not in good.stdout:raise RuntimeError('unmodified test control failed '+good.stdout)
        outcomes=[]
        for label,filename,old,new,test in FAULTS:
            p=src/filename;source=p.read_text()
            if source.count(old)!=1:raise ValueError('mutation site not unique: '+label)
            p.write_text(source.replace(old,new))
            try:r=compile_run(test)
            finally:p.write_text(source)
            if r.returncode==0 and '1 passed' in r.stdout:state='survived'
            elif r.returncode and ('test '+test+' ... FAILED') in r.stdout and '0 passed; 1 failed' in r.stdout and 'panicked at' in r.stdout:state='killed'
            else:raise RuntimeError('invalid mutation execution: '+label)
            outcomes.append(dict(fault=label,failing_test=test if state=='killed' else None,outcome=state));print(label,state,flush=True)
    return dict(revision=commit,source_archive_sha256=digest(buf),runner_sha256=digest(Path(__file__).read_bytes()),linked_dependencies=linked,baseline='4 passed',outcomes=outcomes)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('revision');p.add_argument('cargo_debug',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    d=run(ROOT,a.cargo_debug.resolve(),a.revision);a.out.write_text(json.dumps(d,indent=2)+'\n');raise SystemExit(0 if all(r['outcome']=='killed' for r in d['outcomes']) else 1)
