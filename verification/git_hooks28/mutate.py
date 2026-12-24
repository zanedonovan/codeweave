"""Compile the exact production file-edit module with the same locked native dependency artifacts.
Only two source substitutions, named real filesystem tests, no Cargo/normal-target writes."""
import argparse,hashlib,json,os,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[1]
MODULE='crates/cli/src/lifecycle/git_hooks/files.rs'
MUTATIONS={
 'ignore_exact_named_compare':(
    'observe(dir, name, MAX)?.as_ref() == before,',
    'true,',
    'exact_named_cas_refuses_identical_replacement_inode'),
 'permit_linked_file':(
    'm.is_file() && m.nlink() == 1 && m.uid() == uid()',
    'm.is_file() && m.uid() == uid()',
    'linked_input_is_refused_and_regular_input_still_observed'),
}
def digest(p):
    return hashlib.file_digest(Path(p).open('rb'),'sha256').hexdigest()
def run(ref,target):
    git=lambda *a:subprocess.check_output(['git',*a],cwd=ROOT)
    head=git('rev-parse',ref+'^{commit}').decode().strip()
    baseline=git('show',head+':'+MODULE).decode()
    for before,_,_ in MUTATIONS.values():assert baseline.count(before)==1
    # Cargo 1.100 has per-package out directories; older layouts have debug/deps.
    # Require unique exact direct artifacts instead of arbitrary version/feature selection.
    dirs=sorted(set(target.glob('debug/build/*/*/out')) | {target/'debug/deps'})
    dirs=[p for p in dirs if p.is_dir()]
    deps={}
    for name in ('anyhow','rustix','libc','serde','tempfile'):
        hits=[p for d in dirs for p in d.glob('lib'+name+'-*.rlib')]
        if len(hits)!=1:raise ValueError(f'expected unique matching {name} artifact: {len(hits)}')
        deps[name]=hits[0]
    hashes={n:digest(p)for n,p in deps.items()}
    args=['rustc','--edition=2021','--test','--crate-name','git_hooks_files_mutation']
    for d in dirs:args+=['-L','dependency='+str(d)]
    for name,p in deps.items():args+=['--extern',name+'='+str(p)]
    results=[]
    with tempfile.TemporaryDirectory(prefix='cw28-hook-mutants-') as tmp:
        tmp=Path(tmp);(tmp/'wrapper.rs').write_text('#[path="files.rs"] mod files;\n')
        cases=[('baseline_'+n,(old,old,test))for n,(old,_,test)in MUTATIONS.items()]+list(MUTATIONS.items())
        for name,(old,value,test) in cases:
            (tmp/'files.rs').write_text(baseline.replace(old,value))
            out=tmp/'probe'
            p=subprocess.run([*args,str(tmp/'wrapper.rs'),'-o',str(out)],cwd=tmp,capture_output=True,text=True,timeout=100)
            if p.returncode!=0:raise RuntimeError('unviable compile '+name+' '+p.stderr[-2000:])
            exact='files::tests::'+test
            r=subprocess.run([str(out),exact,'--exact','--nocapture'],cwd=tmp,capture_output=True,text=True,timeout=30)
            good=name.startswith('baseline_')
            # libtest direct executable reports failure 101. Do not count
            # compilation or setup/timeouts as killed mutants.
            if r.returncode!=(0 if good else 101) or ('test '+exact+' ... '+('ok'if good else'FAILED'))not in r.stdout or ('1 passed; 0 failed'if good else'0 passed; 1 failed')not in r.stdout:
                raise RuntimeError(name+': '+(r.stdout+r.stderr)[-1800:])
            results.append({'name':name,'test':exact,'compile_rc':p.returncode,'test_rc':r.returncode,'status':'passed'if good else'killed'})
    assert hashes=={n:digest(p)for n,p in deps.items()}
    return dict(commit=head,source_sha256=hashlib.sha256(baseline.encode()).hexdigest(),
        lock_sha256=hashlib.sha256(git('show',head+':Cargo.lock')).hexdigest(),
        mutator_sha256=digest(Path(__file__)),compiler=subprocess.check_output(['rustc','--version'],text=True).strip(),
        dependency_sha256=hashes,results=results)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--ref',required=True);p.add_argument('--target',required=True,type=Path);p.add_argument('--out',required=True,type=Path);a=p.parse_args()
    d=run(a.ref,a.target.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n');print(json.dumps(d['results']))
