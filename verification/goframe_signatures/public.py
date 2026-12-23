"""Public archive route and exact incoming navigation; no server or application execution."""
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile

MOD = """module app

go 1.21

require (
 github.com/gogf/gf/v2 v2.7.0
 github.com/gin-gonic/gin v1.10.0
)
"""
REQ = """package req
import g "github.com/gogf/gf/v2/frame/g"
type EarlyReq struct { g.Meta `path:"/early"` }
type LateReq struct {
 Count int
 g.Meta `path:"/late"`
}
type GoodRes string
type Result struct{}
"""
WORKER = """package worker
import "context"
import "app/req"
type C struct{}
func (*C) Bad(c context.Context,r *req.EarlyReq)(*req.Result,error){return nil,nil}
func (*C) Good(c context.Context,r *req.LateReq)(req.GoodRes,error){return "",nil}
"""
GIN = """package ui
import g "github.com/gin-gonic/gin"
func Show(c *g.Context){}
func setup(){
 r:=g.Default()
 r.GET("/good",Show)
 z:=&g.Engine{}
 z.GET("/bad",Show)
}
"""
DUP = """package worker
import "context"
import "app/req"
type Other struct{}
func (*Other) Also(c context.Context,r *req.LateReq)(req.GoodRes,error){return "",nil}
"""
FIXTURES = {'go.mod': MOD, 'req/req.go': REQ, 'worker/w.go': WORKER, 'ui/gin.go': GIN}
EARLY=('ANY /early','Bad','calls')
LATE=('ANY /late','Good','calls')
GOOD=('GET /good','Show','references')
BAD=('GET /bad','Show','references')

def sha(p):
    with open(p,'rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()

def field(k,b):
    def var(n):return bytes([n]) if n<128 else bytes([128+n%128])+var(n//128)
    return var(8*k+2)+var(len(b))+b

def measure(old,new,stage=False):
    with tempfile.TemporaryDirectory() as d:
        w=Path(d);src=w/'src';src.mkdir()
        def put(p,s):
            f=src/p;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(s)
        for p,s in FIXTURES.items():put(p,s)
        def cmd(exe,db,*args):
            env=dict(os.environ)
            if exe==old:env['LLVM_PROFILE_FILE']='/dev/null'
            return json.loads(subprocess.check_output([exe,'--repo','r','--json','--db',db,*args],env=env,timeout=60))
        def witness(exe,db):
            with sqlite3.connect(db.as_uri()+'?mode=ro',uri=True)as cx:
                rows={i:(n,p,k,l)for i,n,p,k,l in cx.execute("select id,name,path,kind,start_line from node where repo='r'")}
                routes={n: {'id':i,'path':p,'line':l} for i,(n,p,k,l) in rows.items() if k=='route'}
                e=[]
                for (raw,) in cx.execute("select j.value from file f,json_each(f.data,'$.edges') j where f.repo='r'"):
                    edge=json.loads(raw);m=edge.get('metadata') or {}
                    if m.get('synthesizedBy')=='goframe-route':
                        assert m['registrationVerified'] is False and edge['kind']=='calls'
                    elif m.get('framework')=='gin' and m.get('basis')=='framework-handler':
                        assert edge['kind']=='references'
                    else:continue
                    a,b=edge['source'],edge['target'];assert rows[a][2]=='route'
                    reached=cmd(exe,db,'impact',b,'--depth','1');assert not reached['truncated'] and reached['root']['id']==b
                    assert any(x['from']['id']==a and x['to']['id']==b and x['kind']==edge['kind'] for x in reached['edges']), (edge,reached)
                    e.append({'route':rows[a][0],'target':rows[b][0],'target_path':rows[b][1],'edge':edge})
                e.sort(key=lambda x:(x['route'],x['target'],x['target_path'],x['edge']['kind']))
                assert len(e)==len({(x['route'],x['target'],x['edge']['kind']) for x in e})
                return {'routes':routes,'links':e}
        sig=lambda rows:{(v['route'],v['target'],v['edge']['kind'])for v in rows['links']}
        warm=w/'warm.db';fresh=w/'fresh.db'
        a=cmd(old,warm,'index',src);before=witness(old,warm)
        assert sig(before)=={EARLY,GOOD,BAD},before
        change=cmd(new,warm,'sync',src);cold=cmd(new,fresh,'index',src);after=witness(new,warm);independent=witness(new,fresh)
        want={LATE,GOOD}
        assert sig(independent)==want and set(independent['routes'])=={'ANY /early','ANY /late','GET /good'},independent
        for k in ('ANY /early','GET /good'):
            assert before['routes'][k]==independent['routes'][k]
        if not stage:
            assert change['published'] and change['revision']==cold['revision']!=a['revision'] and not any(change['sourceChanges'].get(k) for k in ('added','modified','removed'))
            assert after==independent
        repeat=cmd(new,fresh,'sync',src);assert not repeat['published'] and repeat['extracted']==0
        observed={}
        def check(name,want,args=(),removed=False):
            u=cmd(new,fresh,'sync',src,*args,*(('--no-scip-guard',)if removed else ()))
            j=w/(name+'.db');f=cmd(new,j,'index',src,*args);assert u['revision']==f['revision']
            x=witness(new,fresh);assert x==witness(new,j) and sig(x)==want,(name,sig(x),want)
            observed[name]={'links':[list(k)for k in sorted(sig(x))],'revision':u['revision'],'routes':sorted(x['routes'])}
        fixed=WORKER.replace('*req.Result,error','*req.GoodRes,error')
        put('worker/w.go',fixed);check('compatible_result',want|{EARLY})
        put('worker/dupe.go',DUP);check('duplicate_handler',{EARLY,GOOD})
        def overlay(p): (w/'x.scip').write_bytes(field(2,field(1,p.encode())+field(5,(src/p).read_bytes())+bytes([48,1])))
        overlay('worker/dupe.go');check('covered_duplicate',{EARLY,GOOD},('--scip',w/'x.scip'))
        (src/'worker/dupe.go').unlink();check('duplicate_removed',want|{EARLY},removed=True)
        for p in ['req/req.go','worker/w.go']:
            overlay(p);check('covered_'+p.replace('/','-'),{GOOD},('--scip',w/'x.scip'))
            check('overlay_removed_'+p.replace('/','-'),want|{EARLY},removed=True)
        put('worker/shadow.go','package worker\ntype error string\n');check('error_shadow',{GOOD})
        (src/'worker/shadow.go').unlink();check('shadow_removed',want|{EARLY})
        put('worker/w.go',WORKER);check('invalid_result_restored',want)
        put('ui/gin.go',GIN.replace('&g.Engine{}','g.New()'));check('initialized_engine',want|{BAD})
        put('ui/gin.go',GIN);check('engine_literal_restored',want)
        return {'previous_sha256':sha(old),'candidate_sha256':sha(new),'transport_sha256':sha(__file__),'fixture_sha256':{k:hashlib.sha256(v.encode()).hexdigest()for k,v in FIXTURES.items()},'stage':stage,'epochs':[{k:x[k]for k in ('revision','extracted','reused','published')}for x in (a,change,cold,repeat)],'previous':before,'upgraded':after,'fresh':independent,'controls':observed,'scope':'Actual local CLI impact and persisted route relationships; no registration or runtime delivery claim. Overlay guards use synthetic exact-source documents.'}

if __name__=='__main__':
    old,new,out=map(lambda a:Path(a).resolve(),sys.argv[1:4]);r=measure(old,new,'--stage' in sys.argv[4:]);out.write_text(json.dumps(r,indent=2)+'\n');print(r['epochs'],list(r['controls']))
