"""Fixed, previously paired twenty unchanged RTK/Vuex/Java/Spring bodies.
No new denominator credit. Native graph rows and pinned assertions unchanged."""
import hashlib,importlib.util,json,os,re,shutil,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
P=H.parent/'portable_bodies/run.py'
Q=H.parent/'quality/phase16_sites.cjs'
sp=importlib.util.spec_from_file_location('portable',P);p=importlib.util.module_from_spec(sp);sp.loader.exec_module(p)
GROUPS=(
    ({'vue-store-extraction':[34,122],'vuex-dispatch-synthesizer':[36],'pinia-store-synthesizer':[32,95],'redux-thunk-synthesizer':[33,91],'rtk-query-synthesizer':[37,168],'frameworks-integration':[1055]},'framework22',('../src','../src/resolution/frameworks/express','../src/extraction/tree-sitter-helpers'),10,42,True),
    ({'frameworks-integration':[327,408,475,539,637,695,713,877]},'mybatis_variants',('../src/extraction/grammars','../src'),8,54,False),
    ({'spring-event-synthesizer':[39,121]},'framework23',('../src',),2,6,False),
)
def native(base,up,cli,bodies,kw):
    # Vite string aliases are prefix matches. Only the exact public graph import
    # is replaceable: grammar initialization must not accidentally resolve to our graph adapter.
    root=base/'native';tests=root/'__tests__';tests.mkdir(parents=True)
    (root/'node_modules').symlink_to(up/'node_modules');(root/'src').symlink_to(up/'src')
    for f,body in bodies.items():(tests/(f+'.test.ts')).write_bytes(body)
    shutil.copyfile(kw['adapter_path'],root/'adapter.mjs')
    for name,file in kw['support_modules'].items():shutil.copyfile(file,root/name)
    fs=['__tests__/'+n+'.test.ts'for n in bodies]
    cfg={'test':{'include':fs,'setupFiles':['./assertions.mjs'],'testTimeout':45000,'hookTimeout':90000,'cache':False,'maxWorkers':1,'minWorkers':1,'fileParallelism':False}}
    (root/'assertions.mjs').write_text("import {beforeEach,expect} from 'vitest';beforeEach(()=>{expect.hasAssertions()});")
    dest=json.dumps(str(root/'adapter.mjs'))
    aliases=','.join('{find:new RegExp('+json.dumps('^'+re.escape(x)+'$')+'),replacement:'+dest+'}'for x in kw['alias_names'])
    (root/'vitest.config.mjs').write_text('const cfg='+json.dumps(cfg)+';cfg.resolve={alias:['+aliases+']};export default cfg;')
    home=root/'home';home.mkdir();temp=root/'temp';temp.mkdir()
    env=dict(os.environ,HOME=str(home),TMPDIR=str(temp),XDG_CONFIG_HOME=str(home),XDG_CACHE_HOME=str(home/'cache'),VITE_USER_NODE_ENV='test',GIT_CONFIG_NOSYSTEM='1',CODEWEAVE_BODY_BINARY=str(cli),SPANNERCG_KERNEL='0',SPANNERCG_NO_DAEMON='1',SPANNERCG_NO_WATCH='1',SPANNERCG_WORKERS='1',NO_COLOR='1')
    out=root/'result.json';r=subprocess.run(['node',up/'node_modules/vitest/vitest.mjs','run','--root',root,'--config',root/'vitest.config.mjs','--reporter=json','--outputFile',out,'--testNamePattern',kw['pattern'],*fs],env=env,cwd=root,capture_output=True,timeout=240)
    if not out.exists():raise RuntimeError(r.stderr.decode()[-1500:])
    result=json.loads(out.read_text());return p.checked_cases(result,r.returncode,(r.stderr+r.stdout).decode(errors='replace'),base,kw['expected_count'],tuple(bodies))

def main(up,cli,out):
    digest=p.digest(cli);manifest={};rows=[];hashes={};support_files={Q,P,Path(__file__).resolve()}
    for selected,adapter,aliases,total,expects,regex in GROUPS:
        bodies=p.pinned_tests(up,p.PIN,list(selected));current=[]
        for file,sites in selected.items():
            name=file+'.test.ts';raw=bodies[file];sha=hashlib.sha256(raw).hexdigest()
            if name in hashes and hashes[name]!=sha:raise ValueError(name)
            hashes[name]=sha
            current+=json.loads(subprocess.check_output(['node',Q,up],input=json.dumps(dict(file=name,lines=sites,source=raw.decode())).encode()))
        assert len(current)==total and sum(r['expect_sites']for r in current)==expects
        support={'cli-core.mjs':H.parent/'portable_bodies/adapter.mjs'}
        if adapter!='framework23':support['cli-graph.mjs']=H.parent/'extended_bodies/graph-adapter.mjs'
        adapter_path=H.parent/adapter/'adapter.mjs'
        support_files.add(adapter_path);support_files.update(support.values())
        kw=dict(pattern='^(?:'+'|'.join(re.escape(r['title'])for r in current)+')$',expected_count=total,adapter_path=adapter_path,alias_names=aliases,support_modules=support,require_assertions=True)
        with tempfile.TemporaryDirectory() as tmp:
            a=p.lane(Path(tmp),up,cli,False,bodies,**kw)
            z=native(Path(tmp),up,cli,bodies,kw) if regex else p.lane(Path(tmp),up,cli,True,bodies,**kw)
        for r in current:
            r.update(reference=a[r['file'],r['title']],rust=z[r['file'],r['title']])
            assert r['reference']['status']=='passed'
            err=r['rust'].get('failure') or ''
            if err and not err.startswith('AssertionError:'):raise ValueError((r['file'],r['line'],err))
        rows+=current
    assert len(rows)==20 and len({(r['file'],r['line'])for r in rows})==20 and sum(r['expect_sites']for r in rows)==102 and p.digest(cli)==digest
    result=dict(upstream=p.PIN,source_sha256=hashes,cli_sha256=digest,cases=rows,transport_sha256={str(x.relative_to(H.parents[1])):p.digest(x)for x in sorted(support_files)},scope='Twenty previously paired unchanged bodies, source line and natural graph-row observations; no new paired credit.')
    out.write_text(json.dumps(result,indent=2)+'\n')
    print({k:sum(r[k]['status']=='passed' for r in rows)for k in ('reference','rust')},flush=True)
    print([(r['file'],r['line'],r['rust'].get('failure','')[:85])for r in rows if r['rust']['status']!='passed'],flush=True)
if __name__=='__main__':
    main(*map(lambda a:Path(a).resolve(),sys.argv[1:]))
