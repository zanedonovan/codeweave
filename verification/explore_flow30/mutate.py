"""Selected exact core faults in isolated compiled source copies; no Cargo writes."""
import argparse
import hashlib
import json
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT=Path(__file__).resolve().parents[2]
FAULTS=[
 ('accept-normalized-bare-name','edge_semantics.rs','&& e.metadata.as_object().is_some_and(|m| m.len() == 2)\n                && e.metadata["ordinaryDirect"] == true','&& e.metadata.as_object().is_some_and(|m| m.len() >= 1)','static_flow::tests::denies_competing_paths_sites_and_non_direct_or_old_evidence'),
 ('accept-ambiguous-shortest-path','static_flow.rs','if found.is_some() {\n                    return Ok(Search::Uncertain);\n                }','if found.is_some() {\n                    continue;\n                }','static_flow::tests::denies_competing_paths_sites_and_non_direct_or_old_evidence'),
 ('expose-unretained-event-literal','event_dispatch.rs','if row.get::<_, bool>(10)?\n            && row.get::<_, bool>(13)?\n            && crate::display_source_allowed','if crate::display_source_allowed','event_dispatch::tests::exact_current_possible_only_site_and_retention_limits'),
]

def sha(p):return hashlib.file_digest(open(p,'rb'),'sha256').hexdigest()

def run(revision,target):
    commit=subprocess.check_output(['git','-C',ROOT,'rev-parse',revision+'^{commit}'],text=True).strip()
    subprocess.run(['git','-C',ROOT,'diff','--exit-code',commit,'--','crates/core/src','crates/core/tests','crates/core/Cargo.toml','Cargo.lock'],check=True,capture_output=True)
    fps=[(p,json.loads(p.read_text())) for p in target.rglob('test-lib-cg_core.json')]
    [(fp,obj)]=[(p,o) for p,o in fps if json.loads(o['features'])==['syntax-hints']]
    dirs=sorted({p.parent.resolve() for suffix in ('*.so','*.dylib','*.rlib','*.a') for p in target.rglob(suffix)})
    links=[a for d in dirs for a in ('-Ldependency='+str(d),'-Lnative='+str(d))]
    deps={}
    for _,name,_,identity in obj['deps']:
        paths=[]
        for f in target.rglob('lib-'+name):
            raw=f.read_text()
            if len(raw)==16 and int.from_bytes(bytes.fromhex(raw),'little')==identity:
                h=f.parent.parent.name if f.parent.name=='fingerprint' else f.parent.name.rsplit('-',1)[-1]
                paths.extend(target.rglob('lib'+name+'-'+h+'.rlib'))
        if len(paths)!=1:raise RuntimeError('missing or ambiguous exact dependency '+name)
        deps[name]=paths[0]
    ext=[a for n,p in sorted(deps.items()) for a in ['--extern',f'{n}={p}']]
    records=[]
    with tempfile.TemporaryDirectory() as work:
        work=Path(work);src=work/'src';shutil.copytree(ROOT/'crates/core/src',src);shutil.copytree(ROOT/'crates/core/tests',work/'tests');exe=work/'probe'
        def compile_one():
            r=subprocess.run(['rustc','--edition=2021','-Awarnings','--test','-Cstrip=symbols','-Cdebuginfo=0','--cfg','feature="syntax-hints"','--crate-name','cg_core',src/'lib.rs',*ext,*links,'-o',exe],capture_output=True,timeout=180)
            if r.returncode:raise RuntimeError('compile failure is not a kill: '+r.stderr.decode(errors='replace')[-1600:])
            if sum(p.stat().st_size for p in work.rglob('*') if p.is_file())>=250*1024**2:raise RuntimeError('isolated cap exceeded')
        def exact(name):return subprocess.run([exe,'--exact',name],capture_output=True,text=True,timeout=60)
        compile_one()
        for name in sorted({f[4] for f in FAULTS}):
            r=exact(name);assert r.returncode==0 and '1 passed; 0 failed' in r.stdout
            records.append({'baseline':name,'passed':True,'binary_sha256':sha(exe)})
        exe.unlink()
        for label,file,old,new,name in FAULTS:
            p=src/file;raw=p.read_text();assert raw.count(old)==1,label
            p.write_text(raw.replace(old,new));compile_one();r=exact(name)
            if r.returncode==0 and '1 passed; 0 failed' in r.stdout: outcome='survived'
            elif r.returncode!=0 and f'test {name} ... FAILED' in r.stdout and '0 passed; 1 failed' in r.stdout and 'panicked at' in r.stdout: outcome='killed'
            else:raise RuntimeError('not an actual named assertion failure: '+label)
            records.append({'fault':label,'test':name,'outcome':outcome,'binary_sha256':sha(exe)});print(label,outcome,flush=True)
            exe.unlink();p.write_text(raw);assert sha(p)==sha(ROOT/'crates/core/src'/file)
    return {'product':commit,'runner_sha256':sha(__file__),'deps_sha256':{k:sha(p) for k,p in deps.items()},'source_sha256':{f[1]:sha(ROOT/'crates/core/src'/f[1]) for f in FAULTS},'records':records,'scope':'Three selected compiling core faults; exact named baseline and assertion failures; not whole-program mutation coverage.'}

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('revision');p.add_argument('target',type=Path);p.add_argument('out',type=Path);a=p.parse_args();d=run(a.revision,a.target.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n');raise SystemExit(0 if all(r.get('outcome','killed')=='killed' for r in d['records']) else 1)
