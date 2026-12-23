"""Replay three complete pinned Vitest suites. No native success/error conversion or synthesized initialization."""
import argparse,hashlib,importlib.util,json,os,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
LOAD=HERE.parent/'portable_bodies/run.py'
spec=importlib.util.spec_from_file_location('portable',LOAD);B=importlib.util.module_from_spec(spec);spec.loader.exec_module(B)
ASSERT=HERE.parent/'task_context/assertions.mjs'
FILES={'integration/mcp-input-limits':[52,57,64,71,78,85,95,102,109],
       'mcp-require-project-path':[43,50,64,71,99,105],
       'mcp-unindexed':[121,139,149,178,210,222,231,263]}
SUPPORT=['adapter.mjs','ordered.py','launcher.cjs','sites.cjs']
def lane(base,up,cli,sources,kind,sites):
    root=base/kind;tests=root/'__tests__';(tests/'integration').mkdir(parents=True)
    (root/'node_modules').symlink_to(up/'node_modules');(root/'src').symlink_to(up/'src')
    for f,s in sources.items():(tests/(f+'.test.ts')).write_bytes(s)
    shutil.copyfile(ASSERT,root/'assertions.mjs');aliases=[]
    if kind=='reference':(root/'dist').symlink_to(up/'dist')
    else:
        for s in SUPPORT[:2]:shutil.copyfile(HERE/s,root/s)
        child=root/'dist/bin/codegraph.js';child.parent.mkdir(parents=True);shutil.copyfile(HERE/'launcher.cjs',child)
        aliases=[{'find':k,'replacement':str(root/'adapter.mjs')} for k in ['../../src/mcp/tools','../src/mcp/tools','../../src/index','../src']]
    (root/'vitest.config.mjs').write_text('export default '+json.dumps({'resolve':{'alias':aliases},'test':{'setupFiles':['./assertions.mjs'],'include':['__tests__/**/*.test.ts'],'maxWorkers':1,'minWorkers':1,'fileParallelism':False,'testTimeout':45000,'hookTimeout':90000,'cache':False}}))
    home=root/'home';home.mkdir();tmp=root/'tmp';tmp.mkdir();counts=root/'count.jsonl';result=root/'result.json'
    env=dict(os.environ,HOME=str(home),TMPDIR=str(tmp),XDG_CACHE_HOME=str(home/'cache'),XDG_CONFIG_HOME=str(home/'config'),CONTEXT_ASSERTIONS=str(counts),CODEWEAVE_BODY_BINARY=str(cli),SPANNERCG_KERNEL='0',SPANNERCG_NO_DAEMON='1',SPANNERCG_NO_WATCH='1',SPANNERCG_WORKERS='1',NO_COLOR='1')
    env.setdefault('LLVM_PROFILE_FILE',str(tmp/'coverage-%m-%p.profraw'))
    # Both endpoints receive identical explicit grants. Individual tests may temporarily narrow them.
    env['SPANNERCG_MCP_TOOLS']='explore,search,files,callers,impact'
    r=subprocess.run(['node',up/'node_modules/vitest/vitest.mjs','run','--root',root,'--config',root/'vitest.config.mjs','--reporter=json','--outputFile',result],cwd=root,env=env,capture_output=True,timeout=240)
    if not result.exists():raise ValueError(r.stderr.decode()[-1500:])
    cases=B.checked_cases(json.loads(result.read_text()),r.returncode,(r.stdout+r.stderr).decode(errors='replace'),base,len(sites),[Path(f).name for f in FILES])
    records=[json.loads(s) for s in counts.read_text().splitlines()];c={a['title']:a['calls'] for a in records}
    if set(c)!={s['title'] for s in sites} or len(c)!=len(records) or set(c)!={t for _,t in cases}:raise ValueError('incomplete assertion observations')
    for (_,t),v in cases.items():
        v.update(observed_assertion_calls=c[t],asserted=c[t]>0)
        if v['status']=='passed' and not v['asserted']:raise ValueError('unasserted success')
    return cases
def run(up,cli,out):
    if os.name!='posix':raise ValueError('POSIX suite only')
    sources=B.pinned_tests(up,B.PIN,FILES);binsha=B.digest(cli)
    sites=json.loads(subprocess.check_output(['node',HERE/'sites.cjs',up],input=json.dumps({f+'.test.ts':s.decode() for f,s in sources.items()}).encode()))
    if len(sites)!=23 or sum(s['expect_sites'] for s in sites)!=56 or any([s['line'] for s in sites if s['file']==f+'.test.ts']!=ls for f,ls in FILES.items()):raise ValueError('site set changed')
    with tempfile.TemporaryDirectory() as w:
        lanes={k:lane(Path(w),up,cli,sources,k,sites) for k in ('reference','rust')}
    rows=[{**s,**{k:r[(Path(s['file']).name,s['title'])] for k,r in lanes.items()}} for s in sites]
    if sources!=B.pinned_tests(up,B.PIN,FILES) or binsha!=B.digest(cli):raise ValueError('source changed')
    counts={k:sum(r[k]['status']=='passed' and r[k]['asserted'] for r in rows) for k in lanes}
    doc=dict(upstream=B.PIN,binary_sha256=binsha,suite_sha256={f:hashlib.sha256(s).hexdigest() for f,s in sources.items()},harness_sha256={str(p.relative_to(HERE.parent)):B.digest(p) for p in (Path(__file__).resolve(),*[HERE/s for s in SUPPORT],ASSERT,LOAD)},scope='23 untouched POSIX cases. Same explicit grants on each endpoint. Original ToolHandler API observes real negotiated native stdio. Direct process tests forward verbatim to rmcp; no injected initialized notification, rootUri routing or native envelope rewrite.',cases=rows,counts=counts)
    out.write_text(json.dumps(doc,indent=2,ensure_ascii=False)+'\n');print(counts);return counts['reference']==23
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);[p.add_argument(k,type=Path) for k in ('upstream','binary','out')];a=p.parse_args();raise SystemExit(0 if run(a.upstream.resolve(),a.binary.resolve(),a.out.resolve()) else 1)
