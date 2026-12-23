"""One unchanged suite, separately observed default vs explicitly retained SQLite source."""
import argparse, hashlib, importlib.util, json, os, shutil, subprocess, tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
LOAD=HERE.parent/'portable_bodies/run.py'
spec=importlib.util.spec_from_file_location('bodies',LOAD); B=importlib.util.module_from_spec(spec);spec.loader.exec_module(B)
SCANNER=HERE.parent/'file_views/sites.cjs'
LINES=[168,182,189,205,214,224,238,251,264,278,290,303,318,329,348,354,365]
def lane(base,up,cli,source,kind):
    root=base/kind;tests=root/'__tests__';tests.mkdir(parents=True)
    (root/'node_modules').symlink_to(up/'node_modules');(root/'src').symlink_to(up/'src')
    (tests/'context.test.ts').write_bytes(source);shutil.copyfile(HERE/'assertions.mjs',root/'assertions.mjs')
    aliases=[]
    if kind!='reference':
        shutil.copyfile(HERE/'adapter.mjs',root/'adapter.mjs');aliases=[{'find':'../src/index','replacement':str(root/'adapter.mjs')}]
    (root/'vitest.config.mjs').write_text('export default '+json.dumps({'resolve':{'alias':aliases},'test':{'setupFiles':['./assertions.mjs'],'include':['__tests__/context.test.ts'],'maxWorkers':1,'minWorkers':1,'testTimeout':45000,'hookTimeout':90000,'cache':False}}))
    home=root/'home';home.mkdir();tmp=root/'tmp';tmp.mkdir();counts=root/'count.jsonl';result=root/'result.json'
    env=dict(os.environ,HOME=str(home),TMPDIR=str(tmp),XDG_CACHE_HOME=str(home/'cache'),XDG_CONFIG_HOME=str(home/'config'),CONTEXT_ASSERTIONS=str(counts),CODEWEAVE_BODY_BINARY=str(cli),CONTEXT_RETAIN=str(int(kind=='retained')),SPANNERCG_KERNEL='0',SPANNERCG_NO_DAEMON='1',SPANNERCG_NO_WATCH='1',SPANNERCG_WORKERS='1',NO_COLOR='1')
    r=subprocess.run(['node',up/'node_modules/vitest/vitest.mjs','run','--root',root,'--config',root/'vitest.config.mjs','--reporter=json','--outputFile',result,'__tests__/context.test.ts'],cwd=root,env=env,capture_output=True,timeout=240)
    if not result.exists():raise ValueError(r.stderr.decode()[-1500:])
    cases=B.checked_cases(json.loads(result.read_text()),r.returncode,(r.stdout+r.stderr).decode(errors='replace'),base,17,['context'])
    records=[json.loads(s) for s in counts.read_text().splitlines()];c={a['title']:a['calls'] for a in records}
    if len(c)!=len(records) or set(c)!={title for file,title in cases}:raise ValueError(f'assertion identifiers differ: {list(c)[:1]} {list(cases)[:1]}')
    for (_,title),d in cases.items():
        d['observed_assertion_calls']=c[title]
        if c[title]==0:d['asserted']=False
        else:d['asserted']=True
        if d['status']=='passed' and not d['asserted']:raise ValueError('unasserted success')
    return cases
def run(up,cli,out):
    inputs=B.pinned_tests(up,B.PIN,['context']);src=inputs['context'];before=B.digest(cli);f='context.test.ts'
    sites=json.loads(subprocess.check_output(['node',SCANNER,up],input=json.dumps({f:src.decode()}).encode()));assert [r['line'] for r in sites]==LINES
    with tempfile.TemporaryDirectory() as w:
        data={kind:lane(Path(w),up,cli,src,kind) for kind in ['reference','default','retained']}
    rows=[]
    for site in sites:
        k=(f,site['title']);rows.append({**site,**{kind:results[k] for kind,results in data.items()}})
    assert before==B.digest(cli) and inputs==B.pinned_tests(up,B.PIN,['context'])
    result=dict(upstream=B.PIN,binary_sha256=before,suite_sha256=hashlib.sha256(src).hexdigest(),
      harness_sha256={str(p.relative_to(HERE.parent)):B.digest(p) for p in (Path(__file__).resolve(),HERE/'adapter.mjs',HERE/'assertions.mjs',SCANNER,LOAD)},
      scope='Unmodified 17 source bodies/expectations. Default port does not store source; retained lane opts into real indexing --store-source. No browser or performance claims.',
      cases=rows,counts={mode:sum(r[mode]['status']=='passed' and r[mode]['asserted'] for r in rows) for mode in data})
    out.write_text(json.dumps(result,indent=2)+'\n');print(result['counts'])
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);[p.add_argument(k,type=Path) for k in ('upstream','binary','out')];a=p.parse_args();run(a.upstream.resolve(),a.binary.resolve(),a.out.resolve())
