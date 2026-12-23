"""Replay unchanged prompt classifier/graph-vocabulary bodies; separate from actual stdin hook."""
import re,argparse,hashlib,importlib.util,json,os,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
LOAD=HERE.parent/'portable_bodies/run.py'
spec=importlib.util.spec_from_file_location('portable',LOAD);B=importlib.util.module_from_spec(spec);spec.loader.exec_module(B)
SCANNER=HERE.parent/'file_views/sites.cjs'
ASSERT=HERE.parent/'task_context/assertions.mjs'
FILES={'frontload-hook':[141,149,157,164,171,176,187,196,201,221,229,237,243,252,269,284,292,299,308,313,319,325],'segment-vocab':[72,84,95,110,114]}
def lane(base,up,cli,probe,sources,kind,pattern):
    root=base/kind;tests=root/'__tests__';tests.mkdir(parents=True)
    (root/'node_modules').symlink_to(up/'node_modules');(root/'src').symlink_to(up/'src')
    for f,s in sources.items():(tests/(f+'.test.ts')).write_bytes(s)
    shutil.copyfile(ASSERT,root/'assertions.mjs');aliases=[]
    if kind!='reference':
        shutil.copyfile(HERE/'adapter.mjs',root/'adapter.mjs');aliases=[{'find':k,'replacement':str(root/'adapter.mjs')} for k in ['../src/directory','../src/search/identifier-segments','../src']]
    (root/'vitest.config.mjs').write_text('export default '+json.dumps({'resolve':{'alias':aliases},'test':{'setupFiles':['./assertions.mjs'],'include':['__tests__/*.test.ts'],'maxWorkers':1,'minWorkers':1,'testTimeout':45000,'hookTimeout':90000,'cache':False}}))
    home=root/'home';home.mkdir();tmp=root/'tmp';tmp.mkdir();counts=root/'count.jsonl';result=root/'result.json'
    env=dict(os.environ,HOME=str(home),TMPDIR=str(tmp),XDG_CACHE_HOME=str(home/'cache'),XDG_CONFIG_HOME=str(home/'config'),CONTEXT_ASSERTIONS=str(counts),CODEWEAVE_BODY_BINARY=str(cli),HOOK_PROBE=str(probe),SPANNERCG_KERNEL='0',SPANNERCG_NO_DAEMON='1',SPANNERCG_NO_WATCH='1',SPANNERCG_WORKERS='1',NO_COLOR='1')
    env.setdefault('LLVM_PROFILE_FILE',str(tmp/'coverage-%m-%p.profraw'))
    r=subprocess.run(['node',up/'node_modules/vitest/vitest.mjs','run','--root',root,'--config',root/'vitest.config.mjs','--reporter=json','--outputFile',result,'--testNamePattern',pattern],cwd=root,env=env,capture_output=True,timeout=240)
    if not result.exists():raise ValueError(r.stderr.decode()[-1500:])
    cases=B.checked_cases(json.loads(result.read_text()),r.returncode,(r.stdout+r.stderr).decode(errors='replace'),base,27,list(FILES))
    records=[json.loads(s) for s in counts.read_text().splitlines()];c={a['title']:a['calls'] for a in records}
    if len(c)!=len(records) or set(c)!={title for file,title in cases}:raise ValueError('incomplete assertion observations')
    for (_,title),d in cases.items():
        d.update(observed_assertion_calls=c[title],asserted=c[title]>0)
        if d['status']=='passed' and not d['asserted']:raise ValueError('unasserted success')
    return cases
def run(up,cli,probe,out):
    inputs=B.pinned_tests(up,B.PIN,FILES);bins=[B.digest(p) for p in (cli,probe)]
    all_sites=json.loads(subprocess.check_output(['node',SCANNER,up],input=json.dumps({f+'.test.ts':s.decode() for f,s in inputs.items()}).encode()))
    sites=[r for r in all_sites if r['line'] in FILES[r['file'].removesuffix('.test.ts')]]
    if any([r['line'] for r in sites if r['file']==f+'.test.ts']!=lines for f,lines in FILES.items()) or sum(r['expect_sites'] for r in sites)!=126:raise ValueError('unexpected pinned source sites')
    pattern='^(?:'+'|'.join(re.escape(r['title']) for r in sites)+')$'
    with tempfile.TemporaryDirectory() as w:
        lanes={k:lane(Path(w),up,cli,probe,inputs,k,pattern) for k in ('reference','rust')}
    rows=[{**r,**{k:results[(r['file'],r['title'])] for k,results in lanes.items()}} for r in sites]
    if bins!=[B.digest(p) for p in (cli,probe)] or inputs!=B.pinned_tests(up,B.PIN,FILES):raise ValueError('changed sources or helpers')
    counts={k:sum(r[k]['status']=='passed' and r[k]['asserted'] for r in rows) for k in lanes}
    out.write_text(json.dumps(dict(upstream=B.PIN,binary_sha256=bins[0],probe_sha256=bins[1],suite_sha256={f:hashlib.sha256(s).hexdigest() for f,s in inputs.items()},harness_sha256={str(p.relative_to(HERE.parent)):B.digest(p) for p in (Path(__file__).resolve(),HERE/'adapter.mjs',ASSERT,SCANNER,LOAD)},scope='22 graph-free classifier bodies+5 metadata reads on real indexed original fixtures using the same Rust library called from prompt-hook; not a claim about vendor hooks/discovery.',cases=rows,counts=counts),indent=2,ensure_ascii=False)+'\n')
    print(counts);return all(v==27 for v in counts.values())
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);[p.add_argument(k,type=Path) for k in ('upstream','binary','probe','out')];a=p.parse_args();raise SystemExit(0 if run(a.upstream.resolve(),a.binary.resolve(),a.probe.resolve(),a.out.resolve()) else 1)
