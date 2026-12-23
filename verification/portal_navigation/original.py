"""Twenty actual original portal test bodies; do not manufacture a mock native GUI/API pass."""
import argparse,hashlib,importlib.util,json,os,re,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
LOAD=HERE.parent/'portable_bodies/run.py'
spec=importlib.util.spec_from_file_location('portable',LOAD);B=importlib.util.module_from_spec(spec);spec.loader.exec_module(B)
AST=HERE.parent/'cli_entrypoints/literals.cjs'
ASSERT=HERE.parent/'task_context/assertions.mjs'
FILES={'portal-code-search':[222,250,283,306,313,327,334], 'portal-dashboard':[37,54,60,73,85,136,155,176,184,190,202,222,237]}
def run(up,out):
    inputs=B.pinned_tests(up,B.PIN,FILES);sites=[]
    for f,src in inputs.items():
        rows=json.loads(subprocess.check_output(['node',AST,up],input=json.dumps(dict(file=f+'.test.ts',source=src.decode())).encode()))
        sites += [r for r in rows if r['line'] in FILES[f]]
    if len(sites)!=20 or sum(r['expect_sites'] for r in sites)!=70:raise ValueError('pinned declaration drift')
    with tempfile.TemporaryDirectory() as w:
        root=Path(w);tests=root/'__tests__';tests.mkdir()
        for path in ('src','node_modules'):(root/path).symlink_to(up/path)
        for f,src in inputs.items():(tests/(f+'.test.ts')).write_bytes(src)
        shutil.copyfile(ASSERT,root/'assertions.mjs')
        (root/'vitest.config.mjs').write_text('export default '+json.dumps({'test':{'setupFiles':['./assertions.mjs'],'include':['__tests__/*.test.ts'],'maxWorkers':1,'minWorkers':1,'fileParallelism':False,'testTimeout':45000,'hookTimeout':90000,'cache':False}}))
        tmp=root/'tmp';tmp.mkdir();home=root/'home';home.mkdir()
        env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_','GOOGLE_','CLOUDSDK_'))}
        count=root/'count.jsonl';result=root/'result.json'
        env.update(HOME=str(home),XDG_CACHE_HOME=str(home/'cache'),XDG_CONFIG_HOME=str(home/'config'),TMPDIR=str(tmp),CONTEXT_ASSERTIONS=str(count),SPANNERCG_TELEMETRY='0')
        filt='^(?:'+'|'.join(re.escape(s['title']) for s in sites)+')$'
        v=subprocess.run(['node',up/'node_modules/vitest/vitest.mjs','run','--root',root,'--config',root/'vitest.config.mjs','--reporter=json','--outputFile',result,'--testNamePattern',filt],cwd=root,env=env,capture_output=True,timeout=240)
        if not result.exists():raise ValueError(v.stderr.decode()[-1500:])
        cases=B.checked_cases(json.loads(result.read_text()),v.returncode,(v.stdout+v.stderr).decode(errors='replace'),root,20,list(FILES))
        rec=[json.loads(s) for s in count.read_text().splitlines()];checks={r['title']:r['calls'] for r in rec}
        if len(rec)!=len(checks) or set(checks)!={s['title'] for s in sites}:raise ValueError('assertion ledger mismatch')
    rows=[]
    for s in sites:
        c=cases[(s['file'],s['title'])];c.update(observed_assertion_calls=checks[s['title']],asserted=checks[s['title']]>0)
        if c['status']=='passed' and not c['asserted']:raise ValueError('unasserted success')
        reason='Existing native portal uses a bounded explicit SQLite site projection, with separate roots and origin coordinates, not this injected JS store.'
        if s['file']=='portal-dashboard.test.ts':reason='Injected collector/runner, raw template markers, route layout/cache/error behavior differs from authenticated snapshot dashboard. Actual local reader contracts measured separately.'
        rows.append({**s,'reference':c,'rust':None,'unpaired_reason':reason})
    if inputs!=B.pinned_tests(up,B.PIN,FILES):raise ValueError('source changed')
    total=sum(r['reference']['status']=='passed' for r in rows)
    out.write_text(json.dumps(dict(upstream=B.PIN,suite_sha256={f:hashlib.sha256(v).hexdigest() for f,v in inputs.items()},harness_sha256={str(p.relative_to(HERE.parent)):B.digest(p) for p in (Path(__file__).resolve(),AST,ASSERT,LOAD)},scope='Reference-only unchanged source bodies. Neither mocked injection nor fabricated native text/API equality is adapter credit. Real public native proof separate.',cases=rows,counts={'reference':total,'rust':None,'actualReferenceAssertions':sum(checks.values())}),indent=2,ensure_ascii=False)+'\n')
    print(total,len(rows),sum(checks.values()))
    return total==20
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('out',type=Path);a=p.parse_args();raise SystemExit(0 if run(a.upstream.resolve(),a.out.resolve()) else 1)
