"""Compile selected actual staged-name guard faults from both production modules.

Uses the exact group's unique direct locked Rust artifacts read-only. No Cargo,
no replacement of normal target/source, no compiled-failure mutation credit.
"""
import argparse
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[1]
MODULES={
    'daemon':('crates/cli/src/lifecycle/daemon_control/files.rs','substituted_stage_is_neither_published_nor_deleted_by_cleanup',{
        'omit_stage_verify':('        staged.verify(bytes)?;','        // selected omission of prepublish named stage proof'),
        'omit_drop_identity':('        if self.live && self.same_named_inode() {','        if self.live {'),
    }),
    'git_hook':('crates/cli/src/lifecycle/git_hooks/files.rs','substituted_git_hook_stage_is_neither_published_nor_deleted',{
        'omit_stage_verify':('        s.verify(&s.name, body)?;','        // selected omission of prepublish named stage proof'),
        'omit_drop_identity':('        if self.live && self.same_named_inode() {','        if self.live {'),
    }),
}

def sha(path):
    with Path(path).open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()


def run(ref,target):
    git=lambda *a:subprocess.check_output(['git',*a],cwd=ROOT)
    head=git('rev-parse',ref+'^{commit}').decode().strip()
    sources={m:git('show',head+':'+path).decode()for m,(path,_,_)in MODULES.items()}
    for module,(_,_,mutations) in MODULES.items():
        for before,_ in mutations.values():assert sources[module].count(before)==1
    dirs=sorted(set(target.glob('debug/build/*/*/out'))|{target/'debug/deps'})
    dirs=[p for p in dirs if p.is_dir()]
    deps={}
    for name in ('anyhow','rustix','libc','serde','tempfile'):
        hits=[p for d in dirs for p in d.glob('lib'+name+'-*.rlib')]
        if len(hits)!=1:raise RuntimeError(f'expected unique matching {name} artifact: {len(hits)}')
        deps[name]=hits[0]
    hashes={n:sha(p)for n,p in deps.items()}
    args=['rustc','--edition=2021','--test','--crate-name','local_stage_mutation']
    for d in dirs:args+=['-L','dependency='+str(d)]
    for n,p in deps.items():args+=['--extern',n+'='+str(p)]
    results=[]
    with tempfile.TemporaryDirectory(prefix='cw29-stage-mutants-')as tmp:
        t=Path(tmp);(t/'wrapper.rs').write_text('#[path="files.rs"] mod files;\n')
        for module,(_,test,mutations)in MODULES.items():
            variants={'baseline':sources[module]}
            variants.update({n:sources[module].replace(old,new)for n,(old,new)in mutations.items()})
            for name,source in variants.items():
                (t/'files.rs').write_text(source);exe=t/'probe'
                compile_result=subprocess.run([*args,str(t/'wrapper.rs'),'-o',str(exe)],cwd=t,capture_output=True,text=True,timeout=100)
                if compile_result.returncode:raise RuntimeError('unviable compile '+module+'/'+name+' '+compile_result.stderr[-1800:])
                exact='files::tests::'+test
                p=subprocess.run([str(exe),exact,'--exact','--nocapture'],cwd=t,capture_output=True,text=True,timeout=30)
                expected=name=='baseline'
                if p.returncode!=(0 if expected else 101) or ('test '+exact+' ... '+('ok'if expected else'FAILED'))not in p.stdout or ('1 passed; 0 failed'if expected else'0 passed; 1 failed')not in p.stdout:
                    raise RuntimeError(module+'/'+name+' '+(p.stdout+p.stderr)[-1800:])
                results.append({'module':module,'variant':name,'test':exact,'compile_rc':0,'test_rc':p.returncode,'status':'passed'if expected else'killed'})
    assert hashes=={n:sha(p)for n,p in deps.items()}
    return {'commit':head,'source_sha256':{MODULES[n][0]:hashlib.sha256(s.encode()).hexdigest()for n,s in sources.items()},'lock_sha256':hashlib.sha256(git('show',head+':Cargo.lock')).hexdigest(),'mutator_sha256':sha(Path(__file__)),'compiler':subprocess.check_output(['rustc','--version'],text=True).strip(),'dependency_sha256':hashes,'results':results}

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--ref',required=True);p.add_argument('--target',required=True,type=Path);p.add_argument('--out',required=True,type=Path);a=p.parse_args()
    d=run(a.ref,a.target.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n');print(json.dumps(d['results']))
