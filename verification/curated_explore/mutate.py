"""Recompile the actual Rust accounting and qualifier modules, one fault per build."""
import argparse,hashlib,json,subprocess,tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
FAULTS=[
 ('join-files-by-path-only','explore_budget','files.insert((repo, path));','files.insert(("", path));','explore_budget::tests::final_counts_distinguish_same_paths_across_repos_and_count_only_visible_text'),
 ('count-unavailable-source','explore_budget','if shown > 0 {','if n.get("code").is_some() {','explore_budget::tests::final_counts_distinguish_same_paths_across_repos_and_count_only_visible_text'),
 ('omit-final-recount-after-fit','explore_budget','            account(result)?;','            if result.get("counts").is_none(){account(result)?;}','explore_budget::tests::fit_drops_optional_groups_and_lower_body_only_when_over_budget'),
 ('tag-unrelated-publisher','edge_semantics','self.metadata["synthesizedBy"] == "redux-thunk"','self.metadata["synthesizedBy"].is_string()','edge_semantics::tests::publisher_and_coordinates_required_and_virtual_or_contract_takes_priority')]
def sha(b):return hashlib.sha256(b).hexdigest()
def run(root,build,rev):
    commit=subprocess.check_output(['git','-C',root,'rev-parse',rev+'^{commit}'],text=True).strip()
    src={n:subprocess.check_output(['git','-C',root,'show',commit+':crates/core/src/'+n+'.rs']).decode() for n in ('model','explore_budget','edge_semantics')}
    def fingerprint(n):return list(build.glob('build/*/*/fingerprint/lib-'+n))+list(build.glob('.fingerprint/*/lib-'+n))
    def select(parent,name):
        deps=json.loads(Path(str(parent)+'.json').read_text())['deps']
        dep,=[d for d in deps if d[1]==name];sig=dep[-1].to_bytes(8,'little').hex()
        target,=[p for p in fingerprint(name) if p.read_text()==sig];return target
    cli,=[f for f in fingerprint('codeweave_cli') if json.loads(Path(str(f)+'.json').read_text())['features']=='[]'];core=select(cli,'cg_core')
    args=[];linked={}
    for n in ('serde','serde_json','anyhow','rusqlite'):
        target=select(core,n)
        if target.parent.name=='fingerprint':
            d=target.parent.parent;obj=d/'out'/('lib'+n+'-'+d.name+'.rlib')
        else:obj=build/'deps'/('lib'+n+'-'+target.parent.name.rsplit('-',1)[1]+'.rlib')
        if not obj.is_file():raise RuntimeError('missing selected compiled dependency '+n)
        linked[n]=obj.name;args+=['--extern',n+'='+str(obj)]
    dirs={p.parent for pattern in ('*.rlib','*.so','*.dylib') for p in build.rglob(pattern)}
    args+=['-Ldependency='+str(d) for d in sorted(dirs)]+['-Lnative='+str(d) for d in sorted({p.parent for p in build.rglob('*.a')})]
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w)
        main=tmp/'main.rs';main.write_text('#![allow(dead_code)]\nmod model;pub use model::Edge;\nmod explore_budget;mod edge_semantics;\n')
        def check(body,test=None):
            for k,v in body.items():(tmp/(k+'.rs')).write_text(v)
            cmd=['rustc','--edition=2021','--test','--crate-name','codeweave_curated_contract',*args,main,'-o',tmp/'tests']
            subprocess.run(cmd,cwd=tmp,capture_output=True,check=True,timeout=80)
            return subprocess.run([tmp/'tests',*(['--exact',test] if test else [])],cwd=tmp,capture_output=True,text=True,timeout=25)
        control=check(src)
        if control.returncode or '5 passed; 0 failed' not in control.stdout:raise RuntimeError('unmodified control failed '+control.stdout)
        outcomes=[]
        for label,n,old,new,test in FAULTS:
            if src[n].count(old)!=1:raise ValueError('mutation site not unique: '+label)
            v=check({**src,n:src[n].replace(old,new)},test)
            if v.returncode==0 and '1 passed' in v.stdout:state='survived'
            elif v.returncode and ('test '+test+' ... FAILED') in v.stdout and '0 passed; 1 failed' in v.stdout and 'panicked at' in v.stdout:state='killed'
            else:raise RuntimeError('invalid test process (not a kill): '+label)
            outcomes.append(dict(fault=label,failing_test=test if state=='killed' else None,outcome=state))
    return dict(revision=commit,module_sha256={k:sha(v.encode()) for k,v in src.items()},linked_dependencies=linked,runner_sha256=sha(Path(__file__).read_bytes()),baseline='5 passed',outcomes=outcomes)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('revision');p.add_argument('cargo_debug',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    d=run(ROOT,a.cargo_debug.resolve(),a.revision);a.out.write_text(json.dumps(d,indent=2)+'\n');print([r['outcome'] for r in d['outcomes']]);raise SystemExit(0 if all(r['outcome']=='killed' for r in d['outcomes']) else 1)
