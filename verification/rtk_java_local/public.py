"""Actual CLI archive, callers and impact observations on bounded authored source."""
import hashlib,json,os,sqlite3,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
API="""import { createApi, fakeBaseQuery } from '@reduxjs/toolkit/query/react';
export const api=createApi({baseQuery:fakeBaseQuery(),endpoints:build=>({
  list:build.query<number,void>({queryFn:()=>({data:7})})
})});
export const {useListQuery}=api;
"""
VIEW="""import {useListQuery as selected} from './api';
export function view(){return selected()}
export function shadow(selected:()=>number){return selected()}
export function nested(){function selected(){return 1}; return selected()}
"""
APP="class Svc { public void run() { } }\nclass App {\n  private Svc svc;\n  public void go() { this.svc.run(); }\n}\n"
WANT={('view','useListQuery'),('go','run')}
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def field(k,b):
    def var(n):return bytes([n]) if n<128 else bytes([128+n%128])+var(n//128)
    return var(8*k+2)+var(len(b))+b
def graph(cx):
    rows=[json.loads(d)for d, in cx.execute("select data from file where repo='r' order by path")]
    nodes={n['id']:(f['path'],n['kind'],n['name'],n['startLine'],n['startColumn'],n['endLine'],n['endColumn'])for f in rows for n in f['nodes']}
    assert len(nodes)==sum(len(f['nodes'])for f in rows)
    edges=[e for f in rows for e in f['edges']]
    return {'nodes':nodes,'edges':sorted(edges,key=lambda e:json.dumps(e,sort_keys=True))}
def measure(old,new,stage):
    with tempfile.TemporaryDirectory(prefix='cw-rtk-java-local-') as name:
        d=Path(name);src=d/'src';src.mkdir()
        def write(p,s): (src/p).write_text(s)
        write('api.ts',API);write('views.ts',VIEW);write('App.java',APP)
        def cmd(exe,db,*args):
            env=dict(os.environ)
            if exe==old:env['LLVM_PROFILE_FILE']='/dev/null'
            return json.loads(subprocess.check_output([exe,'--repo','r','--json','--db',db,*args],env=env,timeout=60,stderr=subprocess.PIPE))
        def get(db):
            with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)as cx:return graph(cx)
        def actual(g):
            return {(g['nodes'][e['source']][2],g['nodes'][e['target']][2]) for e in g['edges'] if e['source'] in g['nodes'] and e['target'] in g['nodes'] and e['kind']=='calls'}
        def witness(exe,db,expected,require_basis=True):
            g=get(db);rows={}
            projected=actual(g)
            assert all((a,b) not in projected for a,b in [('shadow','useListQuery'),('nested','useListQuery'),('view','use__proto__Query')])
            assert projected & WANT==expected,(projected,WANT,expected)
            for e in g['edges']:
                if e['source'] not in g['nodes'] or e['target'] not in g['nodes']:continue
                a,b=g['nodes'][e['source']][2],g['nodes'][e['target']][2]
                if (a,b) not in expected or e['kind']!='calls':continue
                if require_basis:
                    assert e['metadata']['basis'] in ('rtk-generated-hook-import','java-local-explicit-field-member'),e
                    assert e['metadata']['runtimeVerified'] is False
                seen=cmd(exe,db,'impact',e['target'],'--depth','1')
                assert not seen['truncated'] and seen['root']['id']==e['target']
                assert any(x['from']['id']==e['source'] and x['to']['id']==e['target'] and x['kind']=='calls' for x in seen['edges']),seen
                assert (a,b) not in rows
                rows[(a,b)]=dict(source=g['nodes'][e['source']],target=g['nodes'][e['target']],edge=e)
            assert set(rows)==expected
            return {'graph':g,'selected':sorted(rows.values(),key=lambda x:x['source'])}
        warm=d/'warm.db';fresh=d/'fresh.db'
        a=cmd(old,warm,'index',src)
        previous=witness(old,warm,set(),False)
        pinned=sqlite3.connect(warm.resolve().as_uri()+'?mode=ro',uri=True)
        pinned.execute('BEGIN')
        assert graph(pinned)==previous['graph']
        cold=cmd(new,fresh,'index',src); independent=witness(new,fresh,WANT)
        if not stage:
            update=cmd(new,warm,'sync',src)
            assert update['published'] and update['extracted']==3 and update['revision']==cold['revision'],(update,cold)
            assert witness(new,warm,WANT)==independent
            assert graph(pinned)==previous['graph']
        else:update=None
        pinned.rollback();pinned.close()
        repeat=cmd(new,fresh,'sync',src)
        assert not repeat['published'] and repeat['extracted']==0
        controls={}
        def check(name,expected,extra=(),removed=False):
            updated=cmd(new,fresh,'sync',src,*extra,*(('--no-scip-guard',)if removed else ()))
            target=d/(name+'.db')
            result=cmd(new,target,'index',src,*extra)
            assert updated['revision']==result['revision']
            w=witness(new,fresh,expected); assert w==witness(new,target,expected)
            controls[name]=dict(revision=updated['revision'],selected=w['selected'])
        java={('go','run')}; rtk={('view','useListQuery')}
        write('api.ts',API.replace('export const {','const {'));check('private-hook',java)
        write('api.ts',API.replace('export const {','api.useListQuery=other;\nexport const {'));check('replaced-hook',java)
        write('api.ts',API.replace('export const {','change();\nexport const {')+'\nfunction change(){api.useListQuery=other}')
        check('hoisted-replacement',java)
        write('api.ts',API.replace('list:build.query','__proto__:build.query').replace('useListQuery','use__proto__Query'))
        write('views.ts',"import {use__proto__Query} from './api'; export function view(){return use__proto__Query()}")
        check('prototype-is-not-own-hook',java)
        write('api.ts',API);write('views.ts',VIEW);check('restored-hook',WANT)
        write('views.ts',VIEW.replace('import {','import type {'));check('type-only',java)
        write('barrel.ts',"export {useListQuery} from './api';")
        write('views.ts',VIEW.replace('./api','./barrel'));check('barrel',java)
        (src/'barrel.ts').unlink();write('views.ts',VIEW);check('direct-restored',WANT)
        write('api.js','export function useListQuery(){}');check('competing-file',java)
        (src/'api.js').unlink();check('unique-file',WANT)
        write('App.java',APP.replace('public void run()','private void run()'));check('private-method',rtk)
        write('App.java',APP.replace('public void run() { }','public void run() { } public void run(int x) {}'));check('overload',rtk)
        write('App.java',APP);check('method-restored',WANT)
        for path,expected in [('api.ts',java),('views.ts',java),('App.java',rtk)]:
            artifact=d/'one.scip';artifact.write_bytes(field(2,field(1,path.encode())+field(5,(src/path).read_bytes())+bytes([48,1])))
            check('compiler-owned-'+path,expected,('--scip',artifact))
            check('overlay-removed-'+path,WANT,removed=True)
        selected=lambda x:{k:x[k]for k in ('revision','extracted','reused','published')}if x else None
        return {'previous_sha256':sha(old),'candidate_sha256':sha(new),'runner_sha256':sha(__file__),'fixtures':{p:hashlib.sha256(s.encode()).hexdigest()for p,s in [('api.ts',API),('views.ts',VIEW),('App.java',APP)]},'stage':stage,'epochs':[selected(x)for x in (a,update,cold,repeat)],'previous':previous['selected'],'candidate':independent['selected'],'controls':controls,'scope':'Same actual CLI graph and public impact, fresh/warm and pinned-reader checks; compiler coverage is synthetic policy control, SDK separately authenticated.'}
if __name__=='__main__':
    old,new,out=map(lambda a:Path(a).resolve(),sys.argv[1:4])
    result=measure(old,new,'--stage'in sys.argv[4:])
    out.write_text(json.dumps(result,indent=2)+'\n')
    print(result['epochs'],list(result['controls']),flush=True)
