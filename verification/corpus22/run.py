"""Replay the unmodified corpus cases with outputs bound to both native executables and original bytes."""
import argparse,hashlib,importlib.util,json,os,re,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
V=HERE.parent
LANE=V/'portable_bodies/run.py'
AST=V/'quality/phase16_sites.cjs'
PARAM=V/'quality/phase22_parameters.cjs'
sp=importlib.util.spec_from_file_location('checked',LANE);base=importlib.util.module_from_spec(sp);sp.loader.exec_module(base)
SITES={'census':[28,38,44,54,88,94,100,128],'generated-detection':[21,32,37,48],'include-config':[253,263],'extension-mapping':[30,38,43],'foundation':[463,468,475,485,492,500,513]}
def measure(up,cli,probe):
 pin=base.pinned_tests(up,base.PIN,SITES);cases=[]
 for f,lines in SITES.items():
    for ast,sel in [(AST,[i for i in lines if i!=475]),(PARAM,[i for i in lines if i==475])]:
     if sel:cases+=json.loads(subprocess.check_output(['node',ast,up],input=json.dumps({'file':f+'.test.ts','source':pin[f].decode(),'lines':sel}).encode()))
 if len(cases)!=31 or sum(dict(((c['file'],c['line']),c['expect_sites'])for c in cases).values())!=93:raise ValueError('incomplete pinned assertion census')
 pattern='^(?:'+'|'.join(re.escape(x['title']) for x in cases)+')$'
 aliases=['../src/extraction/generated-detection','../src/census/census','../src/census/census-io','../src/project-config','../src/extraction/grammars','../src/extraction','../src/index','../src/directory','../src/db','../src']
 def lane(root,native):
    root.mkdir();(root/'node_modules').symlink_to(up/'node_modules');(root/'src').symlink_to(up/'src')
    testfiles=[]
    for f,src in pin.items():
        dest=root/'__tests__'/(f+'.test.ts');dest.parent.mkdir(exist_ok=True,parents=True);dest.write_bytes(src);testfiles.append(str(dest.relative_to(root)))
    adapter=root/'adapter.mjs';adapter.write_bytes((HERE/'adapter.mjs').read_bytes())
    a=','.join('{find:new RegExp('+json.dumps('^'+re.escape(s)+'$')+'),replacement:'+json.dumps(str(adapter))+'}' for s in aliases) if native else ''
    (root/'assertions.mjs').write_text("import {beforeEach,expect} from 'vitest';beforeEach(()=>{expect.hasAssertions()});")
    cfg={'include':testfiles,'setupFiles':['./assertions.mjs'],'maxWorkers':1,'minWorkers':1,'fileParallelism':False,'cache':False,'testTimeout':60000,'hookTimeout':90000}
    (root/'vitest.config.mjs').write_text('export default {resolve:{alias:['+a+']},test:'+json.dumps(cfg)+'}')
    home=root/'home';home.mkdir();temp=root/'temp';temp.mkdir();out=root/'result.json'
    env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_','GIT_'))}
    env.update(HOME=str(home),TMPDIR=str(temp),XDG_CONFIG_HOME=str(home),XDG_CACHE_HOME=str(home/'cache'),GIT_CONFIG_NOSYSTEM='1',GIT_CONFIG_GLOBAL=os.devnull,NO_COLOR='1',SPANNERCG_KERNEL='0',SPANNERCG_NO_DAEMON='1',SPANNERCG_NO_WATCH='1',SPANNERCG_WORKERS='1',CODEWEAVE_BODY_BINARY=str(cli),CODEWEAVE_CENSUS_SDK=str(probe),VITE_USER_NODE_ENV='test')
    r=subprocess.run(['node',up/'node_modules/vitest/vitest.mjs','run','--root',root,'--config',root/'vitest.config.mjs','--reporter=json','--outputFile',out,'--testNamePattern',pattern,*testfiles],cwd=root,env=env,capture_output=True,timeout=320)
    if not out.exists():raise RuntimeError('missing Vitest report: '+r.stderr.decode()[-1500:])
    result=json.loads(out.read_text());return base.checked_cases(result,r.returncode,(r.stderr+r.stdout).decode(errors='replace'),root,31,tuple(SITES))
 with tempfile.TemporaryDirectory() as work:
    w=Path(work);a=lane(w/'reference',False);b=lane(w/'native',True)
 keys={(x['file'],x['title'])for x in cases}
 if keys!=a.keys()or keys!=b.keys()or base.pinned_tests(up,base.PIN,SITES)!=pin:raise ValueError('source/execution identity mismatch')
 files=(Path(__file__),HERE/'adapter.mjs',LANE,AST,PARAM,V.parent/'crates/indexer/examples/inspect_census.rs')
 return dict(upstream=base.PIN,binary_sha256=base.digest(cli),census_probe_sha256=base.digest(probe),
  sources={str(x.relative_to(V.parent)):base.digest(x)for x in files},
  suites={f+'.test.ts':hashlib.sha256(v).hexdigest()for f,v in pin.items()},
  cases=[{**x,'reference':a[x['file'],x['title']],'rust':b[x['file'],x['title']]}for x in cases])
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('upstream','cli','probe','out'):p.add_argument('--'+n,required=True,type=Path)
 opt=p.parse_args();d=measure(opt.upstream.resolve(),opt.cli.resolve(),opt.probe.resolve())
 opt.out.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n')
 for k in ('reference','rust'):print(k,sum(1 for c in d['cases'] if c[k]['status']=='passed'),'/31')
 for r in d['cases']:
    if any(r[k]['status']!='passed' for k in ('reference','rust')):print(r['line'],r['title'],r['reference'],r['rust'])
 if any(c['reference']['status']!='passed' for c in d['cases']):raise SystemExit(1)
