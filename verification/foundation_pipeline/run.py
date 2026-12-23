"""Preserve original directory layout; replay all 24 original bodies and real expectations."""
import argparse,hashlib,importlib.util,json,os,re,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
V=HERE.parent
LANE=V/'portable_bodies/run.py'
AST=V/'quality/phase16_sites.cjs'
sp=importlib.util.spec_from_file_location('checked',LANE);base=importlib.util.module_from_spec(sp);sp.loader.exec_module(base)
SITES={'foundation':[55,65,80,89,100,106,110,244,253,259,284,312,323,332,420,425,430,435,440],
       'integration/full-pipeline':[93,187,227,253],'unparseable-file-tracking':[36]}
def measure(up,cli,probe):
 pin=base.pinned_tests(up,base.PIN,SITES);cases=[]
 for f,lines in SITES.items():
    inp={'file':f+'.test.ts','source':pin[f].decode(),'lines':lines}
    cases+=json.loads(subprocess.check_output(['node',AST,up],input=json.dumps(inp).encode()))
 if len(cases)!=24 or sum(x['expect_sites']for x in cases)!=69:raise ValueError('incomplete pinned assertion census')
 pattern='^(?:'+'|'.join(re.escape(x['title']) for x in cases)+')$'
 def lane(root,native):
    root.mkdir();(root/'node_modules').symlink_to(up/'node_modules');(root/'src').symlink_to(up/'src')
    testfiles=[]
    for f,src in pin.items():
        dest=root/'__tests__'/(f+'.test.ts');dest.parent.mkdir(exist_ok=True,parents=True);dest.write_bytes(src)
        testfiles.append(str(dest.relative_to(root)))
    adapter=root/'adapter.mjs';adapter.write_bytes((HERE/'adapter.mjs').read_bytes())
    # Only the main API, directory and DB transport move. The original harmless beforeAll grammar
    # warmup can run in both lanes; it is not evidence that the Rust product needs Node or WASM.
    aliases=[{'find':s,'replacement':str(adapter)} for s in ('../../src/index','../src/directory','../src/db','../src/index','../src')] if native else []
    # Vite string aliases also match subpaths; use exact regular expressions instead.
    a=','.join('{find:new RegExp('+json.dumps('^'+re.escape(x['find'])+'$')+'),replacement:'+json.dumps(x['replacement'])+'}' for x in aliases)
    (root/'assertions.mjs').write_text("import {beforeEach,expect} from 'vitest';beforeEach(()=>{expect.hasAssertions()});")
    cfg={'include':testfiles,'setupFiles':['./assertions.mjs'],'maxWorkers':1,'minWorkers':1,'fileParallelism':False,'cache':False,'testTimeout':60000,'hookTimeout':90000}
    (root/'vitest.config.mjs').write_text('export default {resolve:{alias:['+a+']},test:'+json.dumps(cfg)+'}')
    home=root/'home';home.mkdir();temp=root/'temp';temp.mkdir();out=root/'result.json'
    env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_','GIT_'))}
    env.update(HOME=str(home),TMPDIR=str(temp),XDG_CONFIG_HOME=str(home),XDG_CACHE_HOME=str(home/'cache'),GIT_CONFIG_NOSYSTEM='1',GIT_CONFIG_GLOBAL=os.devnull,NO_COLOR='1',SPANNERCG_KERNEL='0',SPANNERCG_NO_DAEMON='1',SPANNERCG_NO_WATCH='1',SPANNERCG_WORKERS='1',CODEWEAVE_BODY_BINARY=str(cli),CODEWEAVE_GRAPH_PROBE=str(probe),VITE_USER_NODE_ENV='test')
    r=subprocess.run(['node',up/'node_modules/vitest/vitest.mjs','run','--root',root,'--config',root/'vitest.config.mjs','--reporter=json','--outputFile',out,'--testNamePattern',pattern,*testfiles],cwd=root,env=env,capture_output=True,timeout=320)
    if not out.exists():raise RuntimeError('missing Vitest report: '+r.stderr.decode()[-1500:])
    result=json.loads(out.read_text())
    observed={str(Path(s['name']).relative_to(root/'__tests__'))for s in result['testResults']}
    if observed!={f+'.test.ts'for f in SITES}:raise ValueError('wrong suite paths')
    return base.checked_cases(result,r.returncode,(r.stderr+r.stdout).decode(errors='replace'),root,24,tuple(Path(f).name for f in SITES))
 with tempfile.TemporaryDirectory() as work:
    w=Path(work);a=lane(w/'reference',False);b=lane(w/'native',True)
 keys={(Path(x['file']).name,x['title'])for x in cases}
 if keys!=a.keys()or keys!=b.keys()or base.pinned_tests(up,base.PIN,SITES)!=pin:raise ValueError('source/execution identity mismatch')
 return dict(upstream=base.PIN,binary_sha256=base.digest(cli),graph_probe_sha256=base.digest(probe),
  sources={str(x.relative_to(V.parent)):base.digest(x)for x in (Path(__file__),HERE/'adapter.mjs',LANE,AST)},
  suites={f+'.test.ts':hashlib.sha256(v).hexdigest()for f,v in pin.items()},
  cases=[{**x,'reference':a[Path(x['file']).name,x['title']],'rust':b[Path(x['file']).name,x['title']]}for x in cases])
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('upstream','cli','probe','out'):p.add_argument('--'+n,required=True,type=Path)
 opt=p.parse_args();d=measure(opt.upstream.resolve(),opt.cli.resolve(),opt.probe.resolve())
 opt.out.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n')
 for k in ('reference','rust'):print(k,sum(1 for c in d['cases'] if c[k]['status']=='passed'),'/24')
 for r in d['cases']:
    if any(r[k]['status']!='passed' for k in ('reference','rust')):print(r['line'],r['title'],r['reference'],r['rust'])
 if any(c['reference']['status']!='passed' for c in d['cases']):raise SystemExit(1)
