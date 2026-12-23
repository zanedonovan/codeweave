"""Preserve original directory layout; replay all 22 original bodies and real expectations."""
import argparse,hashlib,importlib.util,json,os,re,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
V=HERE.parent
LANE=V/'portable_bodies/run.py'
AST=V/'quality/phase16_sites.cjs'
sp=importlib.util.spec_from_file_location('checked',LANE);base=importlib.util.module_from_spec(sp);sp.loader.exec_module(base)
SITES={'wal-deferral':[51,101,114,138,151,165,179,206,239,267,278,332,348,392,404,429],
       'bulk-window-heal':[39],'mcp-debounce-env':[22,28,35,43,50]}
EXCLUSIONS={('wal-deferral.test.ts',151):'Original backpressure returns a JS Promise; the native writer makes a synchronous bounded maintenance attempt.',
 ('wal-deferral.test.ts',179):'Original compares an in-flight Promise object identity; native has no asynchronous checkpoint worker.',
 ('wal-deferral.test.ts',239):'Original samples a callback inside a staged resolver run; native has one atomic publication and no JS progress callback.',
 ('wal-deferral.test.ts',332):'Original seeds partial unresolved-reference batches and counts a callback; native has no partially committed resolver stage.',
 ('wal-deferral.test.ts',348):'Original pauses partially committed batches on a JS Promise; native commits a whole graph atomically.'}
SUPPORT={'storage.mjs':V/'watch_storage/adapter.mjs','cli-core.mjs':V/'portable_bodies/adapter.mjs'}
SUPERVISOR=V/'watch_storage/supervise.py'
PROBE=V.parent/'crates/cli/examples/wal_maintenance_probe.rs'
def measure(up,cli,probe):
 cli_hash,probe_hash=base.digest(cli),base.digest(probe)
 pin=base.pinned_tests(up,base.PIN,SITES);cases=[]
 for f,lines in SITES.items():
    inp={'file':f+'.test.ts','source':pin[f].decode(),'lines':lines}
    cases+=json.loads(subprocess.check_output(['node',AST,up],input=json.dumps(inp).encode()))
 if len(cases)!=22 or sum(x['expect_sites']for x in cases)!=67:raise ValueError('incomplete pinned assertion census')
 pattern='^(?:'+'|'.join(re.escape(x['title']) for x in cases)+')$'
 def lane(root,native,exe):
    select = [x for x in cases if not native or (x['file'],x['line']) not in EXCLUSIONS]
    pattern='^(?:'+'|'.join(re.escape(x['title']) for x in select)+')$'
    expected=len(select)
    root.mkdir();(root/'node_modules').symlink_to(up/'node_modules');(root/'src').symlink_to(up/'src')
    testfiles=[]
    for f,src in pin.items():
        dest=root/'__tests__'/(f+'.test.ts');dest.parent.mkdir(exist_ok=True,parents=True);dest.write_bytes(src)
        testfiles.append(str(dest.relative_to(root)))
    adapter=root/'adapter.mjs';adapter.write_bytes((HERE/'adapter.mjs').read_bytes())
    for n,p in SUPPORT.items():(root/n).write_bytes(p.read_bytes())
    # Exact module aliases only: fixture callbacks and all original assertions remain unchanged.
    aliases=[{'find':s,'replacement':str(adapter)} for s in ('../src/db/wal-valve','../src/mcp/engine','../src/db','../src/index','../src')] if native else []
    # Vite string aliases also match subpaths; use exact regular expressions instead.
    a=','.join('{find:new RegExp('+json.dumps('^'+re.escape(x['find'])+'$')+'),replacement:'+json.dumps(x['replacement'])+'}' for x in aliases)
    counts=root/'counts.jsonl'
    (root/'assertions.mjs').write_text("import fs from 'node:fs';import {beforeEach,afterEach,expect} from 'vitest';beforeEach(()=>expect.hasAssertions());afterEach(ctx=>{fs.appendFileSync("+json.dumps(str(counts))+",JSON.stringify([ctx.task.name,expect.getState().assertionCalls])+'\\n')});")
    cfg={'include':testfiles,'setupFiles':['./assertions.mjs'],'maxWorkers':1,'minWorkers':1,'fileParallelism':False,'cache':False,'testTimeout':60000,'hookTimeout':90000}
    (root/'vitest.config.mjs').write_text('export default {resolve:{alias:['+a+']},test:'+json.dumps(cfg)+'}')
    home=root/'home';home.mkdir();temp=root/'temp';temp.mkdir();out=root/'result.json'
    env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_','GIT_'))}
    env.update(HOME=str(home),TMPDIR=str(temp),XDG_CONFIG_HOME=str(home),XDG_CACHE_HOME=str(home/'cache'),GIT_CONFIG_NOSYSTEM='1',GIT_CONFIG_GLOBAL=os.devnull,NO_COLOR='1',SPANNERCG_KERNEL='0',SPANNERCG_NO_DAEMON='1',SPANNERCG_NO_WATCH='1',SPANNERCG_WORKERS='1',CODEWEAVE_BODY_BINARY=str(exe),CODEWEAVE_GRAPH_PROBE=str(probe),VITE_USER_NODE_ENV='test')
    r=subprocess.run(['node',up/'node_modules/vitest/vitest.mjs','run','--root',root,'--config',root/'vitest.config.mjs','--reporter=json','--outputFile',out,'--testNamePattern',pattern,*testfiles],cwd=root,env=env,capture_output=True,timeout=320)
    if not out.exists():raise RuntimeError('missing Vitest report: '+r.stderr.decode()[-1500:])
    result=json.loads(out.read_text())
    observed={str(Path(s['name']).relative_to(root/'__tests__'))for s in result['testResults']}
    if observed!={f+'.test.ts'for f in SITES}:raise ValueError('wrong suite paths')
    results=base.checked_cases(result,r.returncode,(r.stderr+r.stdout).decode(errors='replace'),root,expected,tuple(Path(f).name for f in SITES))
    rows=list(map(json.loads,counts.read_text().splitlines()))
    if len(rows)!=expected or len({n for n,_ in rows})!=expected:raise ValueError('lost assertion observation')
    for (_,name),r in results.items():
        matches=[n for leaf,n in rows if name.endswith(' '+leaf)]
        if len(matches)!=1:raise ValueError('ambiguous observed title')
        r['assertion_calls']=matches[0]
        if matches[0]<=0:raise ValueError('native/reference executed body did not reach an assertion: '+name)
        if 'failure' in r:r['failure']=re.sub(r'codegraph-test-[A-Za-z0-9]{6}(?=[/\\])', 'codegraph-test-$FIXTURE', r['failure'])
    return results
 with tempfile.TemporaryDirectory() as work:
    w=Path(work);exe=w/'codeweave';exe.symlink_to(cli);(w/'storage-probe').symlink_to(probe)
    (w/'supervise.py').write_bytes(SUPERVISOR.read_bytes())
    a=lane(w/'reference',False,exe);b=lane(w/'native',True,exe)
 keys={(Path(x['file']).name,x['title'])for x in cases}
 if keys!=a.keys()or keys-{(x['file'],x['title'])for x in cases if (x['file'],x['line'])in EXCLUSIONS}!=b.keys()or base.pinned_tests(up,base.PIN,SITES)!=pin:raise ValueError('source/execution identity mismatch')
 if (base.digest(cli),base.digest(probe))!=(cli_hash,probe_hash):raise ValueError('executable changed during replay')
 return dict(upstream=base.PIN,binary_sha256=cli_hash,probe_sha256=probe_hash,
  sources={str(x.relative_to(V.parent)):base.digest(x)for x in (Path(__file__),HERE/'adapter.mjs',LANE,AST,*SUPPORT.values(),SUPERVISOR,PROBE)},
  suites={f+'.test.ts':hashlib.sha256(v).hexdigest()for f,v in pin.items()},
  cases=[{**x,'native_exclusion':EXCLUSIONS.get((x['file'],x['line'])),'reference':a[Path(x['file']).name,x['title']],'rust':b.get((Path(x['file']).name,x['title']))}for x in cases])
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('upstream','cli','probe','out'):p.add_argument('--'+n,required=True,type=Path)
 opt=p.parse_args();d=measure(opt.upstream.resolve(),opt.cli.resolve(),opt.probe.resolve())
 opt.out.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n')
 for k in ('reference','rust'):print(k,sum(1 for c in d['cases'] if c[k] is not None and c[k]['status']=='passed'),'/22 selected')
 for r in d['cases']:
    if any(r[k] is None or r[k]['status']!='passed' for k in ('reference','rust')):print(r['line'],r['title'],r['reference'],r['rust'])
 if any(c['reference']['status']!='passed' for c in d['cases']):raise SystemExit(1)
