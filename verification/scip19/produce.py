"""Generate authentic offline SCIP/tsc control and a single explicitly modified negative."""
import os,tempfile,shutil,hashlib,subprocess,json,sys
from pathlib import Path
H=Path(__file__).resolve().parent
def sha(f):return hashlib.sha256(Path(f).read_bytes()).hexdigest()
def emit(deps,root,out):
    d=Path(deps);compiler=d/'node_modules/.bin/scip-typescript';ts=d/'node_modules/@sourcegraph/scip-typescript/node_modules/typescript/bin/tsc'
    if not ts.is_file():ts=d/'node_modules/typescript/bin/tsc'
    env={**os.environ,'NO_COLOR':'1','npm_config_offline':'true'}
    run=lambda *a:subprocess.check_output(a,cwd=root,env=env,stderr=subprocess.STDOUT,timeout=100,text=True)
    tsc=run('node',ts,'--version').strip();assert tsc=='Version 6.0.3',tsc
    lock=json.loads((d/'package-lock.json').read_text())['packages'];pkg=json.loads((d/'node_modules/@sourcegraph/scip-typescript/package.json').read_text());
    assert pkg['version']=='0.6.2' and lock['node_modules/@sourcegraph/scip-typescript']['integrity']=='sha512-ABean4n8irltY8YAsaJXaJT2QnsM5ZwYjZXiL028HTrbUoAvw+BsIn3rN09lMhl8qH5EgZoq5is6Ux5odP8JMA=='
    run('node',ts,'--noEmit','--project',root/'tsconfig.json')
    run('node',compiler,'index','--cwd',str(root),'--output',str(out),'--no-progress-bar')
    return dict(emitter='@sourcegraph/scip-typescript@0.6.2',npm_integrity=lock['node_modules/@sourcegraph/scip-typescript']['integrity'],compiler=tsc,compiler_check='--noEmit succeeded',lock_sha256=sha(d/'package-lock.json'))
if __name__=='__main__':
    d,od=map(lambda x:Path(x).resolve(),sys.argv[1:]);od.mkdir(exist_ok=True,parents=True)
    # Producer embeds the source URI. Never disclose a user/workspace pathname.
    r=Path(tempfile.gettempdir())/'codeweave-public-scip-ts19';r.mkdir(exist_ok=False,mode=0o700)
    try:
        for p in (H/'fixture').iterdir():shutil.copyfile(p,r/p.name)
        o=emit(d,r,od/'compiler.scip')
        patch=subprocess.check_output(['node',H/'produce.mjs',d,od/'compiler.scip',od/'altered.scip',r],text=True)
        p=r/'store.ts';p.write_text('// moved one declaration line\n'+p.read_text())
        emit(d,r,od/'moved.scip')
        for f in od.glob('*.scip'):
            assert b'/workspace/' not in f.read_bytes() and b'/home/' not in f.read_bytes()
        o.update(negative=json.loads(patch),source_sha256={p.name:sha(p)for p in (H/'fixture').iterdir()},artifacts_sha256={p.name:sha(p)for p in od.glob('*.scip')},generator_sha256=sha(__file__),mutator_sha256=sha(H/'produce.mjs'))
        (od/'compiler.json').write_text(json.dumps(o,indent=2)+'\n');print(o)
    finally:shutil.rmtree(r)
