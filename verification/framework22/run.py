"""Measure 23 unmodified framework, mobile, web store and bounded-identifier bodies."""
import shutil,hashlib,importlib.util,json,os,re,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
P=H.parent/'portable_bodies/run.py'
Q=H.parent/'quality/phase16_sites.cjs'
sp=importlib.util.spec_from_file_location('portable',P);p=importlib.util.module_from_spec(sp);sp.loader.exec_module(p)
S={'rn-event-channel':[31,81,134],'expo-modules':[104,163],'fabric-view':[74],'react-native-bridge':[313],'vue-store-extraction':[34,122],'vuex-dispatch-synthesizer':[36],'pinia-store-synthesizer':[32,95],'redux-thunk-synthesizer':[33,91],'rtk-query-synthesizer':[37,168],'extraction':[6480,6523],'bounded-framework-ids':[25,37,45],'frameworks-integration':[123,1055]}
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
    result=json.loads(out.read_text());return p.checked_cases(result,r.returncode,(r.stderr+r.stdout).decode(errors='replace'),base,23,tuple(bodies))
if __name__=='__main__':
    up,sdk,cli,out=map(lambda a:Path(a).resolve(),sys.argv[1:])
    shas=p.digest(sdk),p.digest(cli);bodies=p.pinned_tests(up,p.PIN,list(S));rows=[];hashes={};os.environ['FW22_SDK']=str(sdk)
    for k,ls in S.items():
        name=k+'.test.ts';src=bodies[k];hashes[name]=hashlib.sha256(src).hexdigest()
        rows+=json.loads(subprocess.check_output(['node',Q,up],input=json.dumps(dict(file=name,lines=ls,source=src.decode())).encode()))
    assert len(rows)==23 and sum(r['expect_sites']for r in rows)==85
    support={'cli-core.mjs':H.parent/'portable_bodies/adapter.mjs','cli-graph.mjs':H.parent/'extended_bodies/graph-adapter.mjs'}
    kw=dict(pattern='^(?:'+'|'.join(re.escape(r['title'])for r in rows)+')$',expected_count=23,adapter_path=H/'adapter.mjs',alias_names=('../src','../src/resolution/frameworks/express','../src/extraction/tree-sitter-helpers'),support_modules=support,require_assertions=True)
    with tempfile.TemporaryDirectory()as tmp:
        a=p.lane(Path(tmp),up,cli,False,bodies,**kw);z=native(Path(tmp),up,cli,bodies,kw)
    for r in rows:r.update(reference=a[r['file'],r['title']],rust=z[r['file'],r['title']])
    assert shas==(p.digest(sdk),p.digest(cli))
    o=dict(upstream=p.PIN,source_sha256=hashes,cli_sha256=shas[1],sdk_sha256=shas[0],cases=rows,transport_sha256={str(x.relative_to(H.parents[1])):p.digest(x)for x in (Q,P,H/'adapter.mjs',Path(__file__).resolve(),*support.values())},scope='Full unchanged framework and mobile test bodies, with readonly projections of actual native fields. Raw edge kind, IDs and metadata preserved. No deployed application or mobile runtime.')
    out.write_text(json.dumps(o,indent=2)+'\n');print({k:[(r['file'],r['line'],r[k].get('failure','')[:85])for r in rows if r[k]['status']!='passed'] for k in ('reference','rust')},flush=True);assert all(r['reference']['status']=='passed'for r in rows)
