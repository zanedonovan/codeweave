"""Compile exact committed watcher scheduler and its new backend state module.

The existing historical single-file mutation runners are not reused against
this changed source layout. Select exact grouped CLI test dependency artifacts;
no normal Cargo writes, failed compiles or test-setup refusals count as kills.
"""
import argparse,hashlib,json,subprocess,tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
FILES=('crates/cli/src/watch_queue.rs','crates/cli/src/watch_queue/backend.rs')
FAULTS=(
    ('accept_superseded_callback',0,'if epoch.is_some_and(|e| !s.backend.accepts(e)) {','if false && epoch.is_some_and(|e| !s.backend.accepts(e)) {','watch_queue::subscription_tests::successful_publication_never_repairs_a_faulted_or_superseded_subscription'),
    ('full_publication_repairs_dead_backend',1,'if matches!(self.phase, Phase::Reconciling { fence: required } if fence >= required) {','if matches!(self.phase, Phase::Reconciling { fence: required } if fence >= required) || matches!(self.phase, Phase::Faulted { .. }) {','watch_queue::subscription_tests::successful_publication_never_repairs_a_faulted_or_superseded_subscription'),
    ('ignore_registration_fence',1,'if matches!(self.phase, Phase::Reconciling { fence: required } if fence >= required) {','if matches!(self.phase, Phase::Reconciling { .. }) {','watch_queue::backend::tests::retry_cap_and_epoch_fence_are_independent_of_full_publication'),
)
def digest(b):return hashlib.sha256(b).hexdigest()
def sha(p):
    with Path(p).open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()

def run(ref,build):
    git=lambda *a:subprocess.check_output(['git',*a],cwd=ROOT)
    head=git('rev-parse',ref+'^{commit}').decode().strip()
    sources=[git('show',head+':'+p).decode()for p in FILES]
    for name,i,old,_,_ in FAULTS:assert sources[i].count(old)==1,name
    def fingerprints(name):return list(build.glob('build/*/*/fingerprint/'+name))+list(build.glob('.fingerprint/*/'+name))
    selected=[f for f in fingerprints('test-lib-codeweave_cli')if json.loads(Path(str(f)+'.json').read_text())['features']=='[]']
    if len(selected)!=1:raise RuntimeError('need one exact grouped ordinary CLI test fingerprint')
    deps=json.loads(Path(str(selected[0])+'.json').read_text())['deps'];externs=[];bound={};artifacts={}
    for name in ('tokio','serde_json'):
        d,=[r for r in deps if r[1]==name]
        ident=d[-1].to_bytes(8,'little').hex()
        hit,=[f for f in fingerprints('lib-'+name)if f.read_text()==ident]
        if hit.parent.name=='fingerprint':
            parent=hit.parent.parent;obj=parent/'out'/('lib'+name+'-'+parent.name+'.rlib')
        else:obj=build/'deps'/('lib'+name+'-'+hit.parent.name.rsplit('-',1)[1]+'.rlib')
        assert obj.is_file();artifacts[name]=obj;bound[name]=sha(obj);externs+=['--extern',name+'='+str(obj)]
    dirs={p.parent for pattern in ('*.rlib','*.so','*.dylib')for p in build.rglob(pattern)}
    args=['rustc','--edition=2021','--test','--crate-name','local_watch_health_mutation',*externs,*['-Ldependency='+str(d)for d in sorted(dirs)]]
    results=[]
    with tempfile.TemporaryDirectory(prefix='cw30-watch-mutants-')as tmp:
        t=Path(tmp);(t/'wrapper.rs').write_text('mod watch_queue;\n');(t/'watch_queue').mkdir()
        targets=(t/'watch_queue.rs',t/'watch_queue/backend.rs')
        def compile_run(bodies,tests,expected,label):
            for path,body in zip(targets,bodies):path.write_text(body)
            exe=t/'probe'
            p=subprocess.run([*args,str(t/'wrapper.rs'),'-o',str(exe)],cwd=t,capture_output=True,text=True,timeout=100)
            if p.returncode:raise RuntimeError(label+' unviable compile: '+p.stderr[-1600:])
            for test in tests:
                r=subprocess.run([str(exe),test,'--exact','--nocapture'],cwd=t,capture_output=True,text=True,timeout=30)
                if r.returncode!=(0 if expected else 101) or ('test '+test+' ... '+('ok'if expected else'FAILED'))not in r.stdout or ('1 passed; 0 failed'if expected else'0 passed; 1 failed')not in r.stdout:
                    raise RuntimeError(label+' unexpected assertion outcome: '+(r.stdout+r.stderr)[-1800:])
                results.append({'variant':label,'test':test,'compile_rc':0,'test_rc':r.returncode,'status':'passed'if expected else'killed'})
        compile_run(sources,sorted({f[-1]for f in FAULTS}),True,'baseline')
        for name,i,old,new,test in FAULTS:
            mutated=sources.copy();mutated[i]=mutated[i].replace(old,new)
            compile_run(mutated,[test],False,name)
    assert bound=={n:sha(p)for n,p in artifacts.items()}
    return {'commit':head,'source_sha256':{p:digest(s.encode())for p,s in zip(FILES,sources)},'lock_sha256':digest(git('show',head+':Cargo.lock')),'mutator_sha256':sha(Path(__file__)),'compiler':subprocess.check_output(['rustc','--version'],text=True).strip(),'dependency_sha256':bound,'results':results}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--ref',required=True);p.add_argument('--build',required=True,type=Path);p.add_argument('--out',required=True,type=Path);a=p.parse_args();d=run(a.ref,a.build.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n');print(json.dumps(d['results']))
