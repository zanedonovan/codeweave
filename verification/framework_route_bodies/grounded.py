#!/usr/bin/env python3
"""Public local index plus real in-process Python and net/http request controls. No socket is opened."""
import argparse,hashlib,json,os,sqlite3,subprocess,sys,tempfile
from pathlib import Path
GO='''package server
import h "net/http"
func serve(w h.ResponseWriter,r *h.Request) { w.WriteHeader(204) }
func Register(){h.HandleFunc("/ready", serve)}
'''
GOTEST='''package server
import ("testing";"net/http";"net/http/httptest")
func TestRegistration(t *testing.T) {
 http.DefaultServeMux=http.NewServeMux()
 Register()
 for path,want:=range map[string]int{"/ready":204,"/absent":404}{
  w:=httptest.NewRecorder()
  http.DefaultServeMux.ServeHTTP(w,httptest.NewRequest("GET",path,nil))
  if w.Code!=want{t.Fatalf("%s=%d, want %d",path,w.Code,want)}
 }
}
'''
PY='''class UserService:
    def __init__(self):
        self.db = None

def bootstrap():
    return UserService()
'''
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def run(exe):
    with tempfile.TemporaryDirectory() as w:
        w=Path(w);p=w/'project';db=w/'graph.db';home=w/'home';home.mkdir()
        def put(f,s):
            file=p/f;file.parent.mkdir(exist_ok=True,parents=True);file.write_text(s)
        def record(**v):return {'name':'react','basis':'declaredDependency',**v}
        def log(*cmd,cwd=p):return subprocess.check_output(cmd,cwd=cwd,env=env,text=True,stderr=subprocess.STDOUT)
        def cli(*a):return json.loads(log(exe,'--repo','r','--db',db,*a))
        def typed():
            with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as con:
                return con.execute("SELECT a.path,a.name,e.kind,b.path,b.name,b.kind FROM edge e JOIN node a ON a.repo=e.repo AND a.id=e.src JOIN node b ON b.repo=e.repo AND b.id=e.dst WHERE (a.path='app.py' AND a.name='bootstrap' AND b.name='UserService') OR (a.kind='route' AND a.path LIKE 'server/%') ORDER BY 1,2,3,4,5").fetchall()
        env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home),GOPROXY='off',GOSUMDB='off',GOTOOLCHAIN='local',GOWORK='off')
        manifest='{"dependencies":{"react":"^18.0.0"}}'
        sources={'app.py':PY,'server/server.go':GO,'server/server_test.go':GOTEST,'server/go.mod':'module example.org/service\ngo 1.22\n','one/package.json':manifest,'one/src/x.ts':'export const x=1;\n','other/package.json':manifest,'other/sub/package.json':'{}','other/sub/x.ts':'export const x=1;\n','miss/package.json':'{"dependencies":{"react":"npm:other@18.0.0"}}','miss/x.ts':'export const x=1;\n','bogus/package.json':'{"dependencies":{"react":"18.0.0.7"}}','bogus/x.ts':'export const x=1;\n'}
        for f,s in sources.items():put(f,s)
        put('external.private',manifest)
        for t in ['hard','link']:
            put(t+'/x.ts','export const x=1;\n'); dest=p/t/'package.json'
            if t=='hard':os.link(p/'external.private',dest)
            else:dest.symlink_to('../external.private')
        runtime_py=log(sys.executable,'-I','-c',"exec(open('app.py').read()); assert type(bootstrap()) is UserService; print('ordinary local construction')").strip()
        # A known-incompatible literal arity is source observable and not a constructor target.
        fail=log(sys.executable,'-I','-c',"exec(open('app.py').read());\ntry: UserService(1)\nexcept TypeError: print('known arity mismatch')\nelse: raise AssertionError('missing TypeError')").strip()
        runtime_go=log('go','test','-count=1','-run','^TestRegistration$','.',cwd=p/'server').strip()
        cold=cli('index',p);initial=cli('status')['frameworkEvidence'];assert initial==[record(manifest='one/package.json')],initial
        # The corpus includes real Go, Python and plain TypeScript, not a component/route synthesized from the dependency.
        assert not cli('query','react','--kind','route')['nodes']
        expected=[('app.py','bootstrap','instantiates','app.py','UserService','class'),('server/server.go','ANY /ready','references','server/server.go','serve','function')]
        actual=typed();assert actual==expected,actual
        nav={q:cli('query',q,'--kind',k)['nodes'] for q,k in [('UserService','class'),('/ready','route')]};assert all(len(v)==1 for v in nav.values()),nav
        assert cli('index',p)['revision']==cold['revision'] and typed()==expected
        put('one/package.json','{}');rev=cli('index',p)['revision'];assert rev!=cold['revision'] and cli('status')['frameworkEvidence']==[] and typed()==expected
        put('app.py',PY+'UserService=lambda: None\n');put('server/server.go',GO.replace('h.HandleFunc("/ready", serve)','_ = serve'))
        last=cli('index',p)['revision']; survived=typed(); routes=cli('query','/ready','--kind','route')['nodes'];assert last!=rev and not any(x[2] in {'instantiates','calls'} and x[5]=='class' or x[0]=='server/server.go' for x in survived) and not routes,(last==rev,survived,routes)
        return dict(cli_sha256=sha(exe),runner_sha256=sha(Path(__file__)),files_sha256={k:hashlib.sha256(v.encode()).hexdigest() for k,v in sources.items()},runtime={'python':sys.version,'result':runtime_py,'negative':fail,'go':log('go','version').strip(),'go_test':runtime_go,'request':{'/ready':204,'/absent':404,'transport':'in-process httptest without sockets'}},initial=initial,edges=actual,post_rebind_other_relations=survived,warm_cache=True,one_manifest_only_retracted=True,removing_registration_and_rebinding_class_retracted=True)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    a.out.write_text(json.dumps(run(a.binary.resolve()),indent=2,ensure_ascii=False)+'\n');print('runtime, public CLI, typed cold/warm, and independent source/manifest retraction passed')
