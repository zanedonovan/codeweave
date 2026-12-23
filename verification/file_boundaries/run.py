"""Re-run three complete pinned body groups in isolation; keep native pre-assertion failures visible."""
import argparse,hashlib,importlib.util,json,os,re,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).parent.resolve()
V=HERE.parent
LANE=V/'portable_bodies/run.py'
AST=V/'quality/phase16_sites.cjs'
SUPPORT={'adapter.mjs':HERE/'adapter.mjs','cli-core.mjs':V/'portable_bodies/adapter.mjs',
         'storage.mjs':V/'watch_storage/adapter.mjs','local-corpus.mjs':V/'local_corpus/adapter.mjs'}
SUPERVISOR=V/'watch_storage/supervise.py'
PROBE=V.parent/'crates/cli/examples/file_boundary_probe.rs'
LINES=[53,65,77,89,101,113,125,137,216,220,224,228,233,238,247,252,257,263,282,545,570,599]
mod=importlib.util.spec_from_file_location('checked',LANE);base=importlib.util.module_from_spec(mod);mod.loader.exec_module(base)
def execute(root,up,cli,source,rows,native,guard):
    tests=root/'__tests__';tests.mkdir(parents=True)
    (root/'node_modules').symlink_to(up/'node_modules');(root/'src').symlink_to(up/'src')
    for n,p in SUPPORT.items():shutil.copyfile(p,root/n)
    (tests/'security.test.ts').write_bytes(source)
    (root/'counts.mjs').write_text("""
import fs from 'node:fs'; import {beforeEach,afterEach,expect} from 'vitest';
"""+("beforeEach(()=>{expect.hasAssertions()});" if guard else "")+"""
afterEach(ctx=>{const state=expect.getState();
 fs.appendFileSync(process.env.FILE_BOUNDARY_COUNTS,JSON.stringify([ctx.task.name,[state.assertionCalls,process.pid]])+'\\n');
});""")
    names=['../src/utils','../src/index','../src/db','../src/db/queries','../src/extraction','../src/mcp/tools']
    alias=','.join('{find:new RegExp('+json.dumps('^'+re.escape(n)+'$')+'),replacement:'+json.dumps(str(root/'adapter.mjs'))+'}' for n in names) if native else ''
    (root/'vitest.config.mjs').write_text('export default {resolve:{alias:['+alias+']},test:'+json.dumps({
      'include':['__tests__/security.test.ts'],'setupFiles':['./counts.mjs'],'maxWorkers':1,'minWorkers':1,
      'fileParallelism':False,'cache':False,'testTimeout':55000,'hookTimeout':90000})+'}')
    home=root/'home';home.mkdir();temp=root/'tmp';temp.mkdir();counts=root/'counts.jsonl';out=root/'result.json'
    env={k:v for k,v in os.environ.items() if not k.startswith(('CODEWEAVE_','SPANNERCG_','GIT_'))}
    env.update(HOME=str(home),TMPDIR=str(temp),XDG_CONFIG_HOME=str(home),XDG_CACHE_HOME=str(home),
      SPANNERCG_NO_DAEMON='1',SPANNERCG_NO_WATCH='1',SPANNERCG_KERNEL='0',SPANNERCG_WORKERS='1',GIT_CONFIG_NOSYSTEM='1',
      GIT_CONFIG_GLOBAL=os.devnull,FILE_BOUNDARY_COUNTS=str(counts),NO_COLOR='1',CODEWEAVE_BODY_BINARY=str(cli),VITE_USER_NODE_ENV='test')
    pattern='^(?:'+'|'.join(re.escape(r['title']) for r in rows)+')$'
    proc=subprocess.run(['node',up/'node_modules/vitest/vitest.mjs','run','--root',root,'--config',root/'vitest.config.mjs','--reporter=json','--outputFile',out,'--testNamePattern',pattern,'__tests__/security.test.ts'],
                        capture_output=True,env=env,cwd=root,timeout=240)
    if not out.exists():raise ValueError('Vitest did not return results: '+proc.stderr.decode(errors='replace')[-1000:])
    result=base.checked_cases(json.loads(out.read_bytes()),proc.returncode,(proc.stderr+proc.stdout).decode(errors='replace'),root,len(rows),('security',))
    entries=list(map(json.loads,counts.read_text().splitlines()));calls=dict(entries)
    if len(calls)!=len(entries) or len(calls)!=len(rows): raise ValueError(f'assertion observer lost cases: {calls}')
    for r in rows:
        k=('security.test.ts',r['title']); matching=[n for n in calls if r['title'].endswith(' '+n)]
        if len(matching)!=1:raise ValueError('ambiguous observed title')
        count,pid=calls[matching[0]]
        if not isinstance(count,int) or count<0:raise ValueError('corrupt assertion count')
        result[k]['assertion_calls']=count
        if r['line']==53 and 'failure' in result[k]:
            result[k]['failure']=result[k]['failure'].replace(f'expected NaN to be {pid} //', 'expected NaN to be $VITEST_PID //')
    return result
def run(up,cli,probe):
    pin=base.pinned_tests(up,base.PIN,('security',));src=pin['security']
    rows=json.loads(subprocess.check_output(['node',AST,up],input=json.dumps({'file':'security.test.ts','source':src.decode(),'lines':LINES}).encode()))
    if [r['line']for r in rows]!=LINES or sum(r['expect_sites']for r in rows)!=38:raise ValueError('changed original body census')
    with tempfile.TemporaryDirectory() as work:
        d=Path(work);f=d/'codeweave';p=d/'storage-probe'
        f.symlink_to(cli);p.symlink_to(probe);shutil.copyfile(SUPERVISOR,d/'supervise.py')
        a=execute(d/'reference',up,f,src,rows,False,True)
        b=execute(d/'native',up,f,src,rows,True,True)
        lone=[r for r in rows if r['line']==263];key=(lone[0]['file'],lone[0]['title'])
        raw={n:execute(d/('literal-'+n),up,f,src,lone,n=='rust',False)[key] for n in ('reference','rust')}
        if base.pinned_tests(up,base.PIN,('security',))!=pin:raise ValueError('upstream tests changed')
        sources=[*SUPPORT.values(),SUPERVISOR,AST,LANE,PROBE,Path(__file__).resolve()]
        return dict(upstream=base.PIN,binary_sha256=base.digest(cli),probe_sha256=base.digest(probe),
          sources={str(s.relative_to(V.parent)):base.digest(s)for s in sources},
          suites={'security.test.ts':hashlib.sha256(src).hexdigest()},line_263_unguarded=raw,
          cases=[{**r,'reference':a[r['file'],r['title']],'rust':b[r['file'],r['title']]}for r in rows])
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('upstream','cli','probe','out'):p.add_argument('--'+n,type=Path,required=True)
    opt=p.parse_args();d=run(opt.upstream.resolve(),opt.cli.resolve(),opt.probe.resolve())
    opt.out.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n')
    for k in ('reference','rust'):print(k,sum(1 for c in d['cases'] if c[k]['status']=='passed'),'/22')
    for c in d['cases']: print(c['line'],c['reference'],c['rust'])
    print('263 without assertion guard',d['line_263_unguarded'])
