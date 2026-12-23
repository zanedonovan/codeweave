"""Compile one real catalog module per fault with this CLI build's genuine dependencies (no source tree edits)."""
import argparse,hashlib,json,os,subprocess,tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
FAULTS=[
 ('advertise-unbound-path','if !path_alias {','if path_alias {','validation_tests::project_path_visibility_is_a_per_session_projection_not_a_shared_grant'),
 ('count-unicode-characters-instead-of-bytes','v.len() <= MAX_TEXT_BYTES','v.chars().count() <= MAX_TEXT_BYTES','validation_tests::text_errors_identify_the_field_and_bound_without_reflecting_input'),
 ('reflect-unrecognized-field','.context("unknown argument; consult tools/list")?','.with_context(|| format!("unknown argument {k}"))?', 'validation_tests::text_errors_identify_the_field_and_bound_without_reflecting_input')]
def digest(data):return hashlib.sha256(data).hexdigest()
def run(root,build,rev):
    commit=subprocess.check_output(['git','-C',root,'rev-parse',rev+'^{commit}'],text=True).strip()
    src=subprocess.check_output(['git','-C',root,'show',commit+':crates/cli/src/catalog.rs']).decode()
    def fingerprints(name):
        return list(build.glob('build/*/*/fingerprint/lib-'+name))+list(build.glob('.fingerprint/*/lib-'+name))
    fp,=fingerprints('codeweave_cli')
    deps=json.loads(Path(str(fp)+'.json').read_text())['deps']
    # Select exactly the dependency fingerprints Cargo linked for the real CLI, not an arbitrary matching rlib.
    externs=[];bound={}
    for name in ('rmcp','serde_json','cg_core','anyhow'):
        row,=[r for r in deps if r[1]==name];ident=row[-1].to_bytes(8,'little').hex()
        target,=[f for f in fingerprints(name) if f.read_text()==ident]
        if target.parent.name=='fingerprint':
            d=target.parent.parent; obj=d/'out'/('lib'+name+'-'+d.name+'.rlib')
        else:
            suffix=target.parent.name.rsplit('-',1)[1]
            obj=build/'deps'/('lib'+name+'-'+suffix+'.rlib')
        if not obj.is_file():raise RuntimeError('missing selected compiled dependency '+name)
        bound[name]=obj.name;externs+=['--extern',name+'='+str(obj)]
    dirs={p.parent for p in build.rglob('*.rlib')}|{p.parent for p in build.rglob('*.so')}|{p.parent for p in build.rglob('*.dylib')}
    native={p.parent for p in build.rglob('*.a')}
    cmd=['rustc','--edition=2021','--test','--crate-name','codeweave_pinned_catalog',*externs,*['-Ldependency='+str(d) for d in sorted(dirs)],*['-Lnative='+str(d) for d in sorted(native)]]
    result=[]
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w);p=tmp/'catalog.rs';exe=tmp/'catalog_test'
        def compile_run(body,name=None):
            p.write_text(body);subprocess.run([*cmd,str(p),'-o',str(exe)],cwd=tmp,check=True,timeout=80,capture_output=True)
            return subprocess.run([exe,*(['--exact',name] if name else [])],cwd=tmp,text=True,capture_output=True,timeout=15)
        good=compile_run(src)
        if good.returncode!=0 or '5 passed; 0 failed' not in good.stdout:raise RuntimeError('unmodified module tests not green: '+good.stdout[-500:])
        for label,old,new,name in FAULTS:
            if src.count(old)!=1:raise RuntimeError('mutant site is not unique')
            r=compile_run(src.replace(old,new),name)
            if r.returncode==0 and '1 passed' in r.stdout:state='survived'
            elif r.returncode and ('test '+name+' ... FAILED') in r.stdout and '0 passed; 1 failed' in r.stdout and 'panicked at' in r.stdout:state='killed'
            else:raise RuntimeError('compiler/runner error is not a kill')
            result.append(dict(fault=label,failing_test=name,outcome=state))
    return dict(revision=commit,module_sha256=digest(src.encode()),runner_sha256=digest(Path(__file__).read_bytes()),linked_dependencies=bound,control='5 real catalog tests passed',results=result)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('revision');p.add_argument('cargo_debug',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    d=run(ROOT,a.cargo_debug.resolve(),a.revision);a.out.write_text(json.dumps(d,indent=2)+'\n');print([r['outcome'] for r in d['results']]);raise SystemExit(0 if all(r['outcome']=='killed' for r in d['results']) else 1)
