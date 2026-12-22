"""Real Go and C# compilers vs published navigation, no fixture execution or network."""
import argparse,hashlib,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
def sha(p):
 with open(p,'rb')as f:return hashlib.file_digest(f,'sha256').hexdigest()
SOURCE="""package api
import "net/http"
type A struct{}
type B struct{}
func (*A) Log(path string) {}
func (*B) Log(path string) {}
type Repo struct { tree *A; external http.Handler }
type Handler struct{}
func (Handler) ServeHTTP() {}
func (r *Repo) Save(path string){r.tree.Log(path)}
func (r *Repo) Web(){r.external.ServeHTTP(nil,nil)}
func Local(){x:=B{};x.Log("hello")}
func Param(x A){x.Log("there")}
func New() A {return A{}}
func Temporary(){New().Log("bad")}
"""
def measure(up,go,sdk,cli,probe):
 cases=[]
 with tempfile.TemporaryDirectory() as w:
  w=Path(w);p=w/'repo';p.mkdir();db=w/'graph.sqlite';observer=w/'observe'
  env=dict(os.environ,GOPROXY='off',GOSUMDB='off',GOTOOLCHAIN='local',DOTNET_CLI_HOME=str(w),DOTNET_CLI_TELEMETRY_OPTOUT='1');env.setdefault('LLVM_PROFILE_FILE',str(w/'run.profraw'))
  def run(*cmd):return subprocess.check_output(cmd,cwd=w,env=env,text=True)
  def graph(*xs):return json.loads(run(cli,'--db',db,'--repo','r','--json',*xs))
  run(go,'build','-o',observer,HERE/'check.go')
  original=subprocess.check_output(['git','-C',up,'show','0be8aa41994daa80a3f2262bed4c6ff12dc4494b:__tests__/resolution.test.ts'])
  fixtures=json.loads(subprocess.check_output(['node',HERE/'fixtures.cjs',up],input=original))
  originals=[]
  for key,local,external in [('2610',{'Save':'Put'},{'Write':'Exec','Read':'QueryRow'}),('2683',{'handle':'InsertRoute'},{'dispatch':'ServeHTTP'})]:
   (p/'actual.go').write_text(fixtures[key]);checked=json.loads(run(observer,p/'actual.go'));assert not checked['errors'],checked
   graph('index',p)
   for fn,member in {**local,**external}.items():
    [hit]=[h for h in checked['calls']if h['Caller']==fn and h['Name']==member]
    res=graph('callees',fn,'--file','actual.go')
    payload=json.dumps({'id':res['root']['id'],'depth':1});walk=json.loads(subprocess.check_output([probe,'callGraph',db,'r'],input=payload,text=True,env=env))
    assert walk['revision'] and not walk['result'].get('truncated'); sdk_edges=walk['result']['edges']
    ns={n['id']:n for n in [res['root'],*res['nodes']]}
    relevant=[e for e in res['edges']if e['kind']=='calls' and ns[e['to']['id']]['name']==member]
    if fn in local:
     [e]=relevant;assert (e['line'],e['column'],ns[e['to']['id']]['startLine'])==(hit['Line'],hit['Column'],hit['DeclaredLine']),(key,fn,e,hit)
    else:assert not relevant and hit['Package'] in ('database/sql','net/http'),(key,fn,hit,relevant)
    sdk_nodes={n['id']:n for n in walk['result']['nodes']};matches=[e for e in sdk_edges if e['source']==res['root']['id'] and e['kind']=='calls' and sdk_nodes[e['target']]['name']==member]
    assert len(matches)==len(relevant) and all(e['target']==relevant[0]['to']['id']for e in matches),(key,fn,matches,relevant)
   originals.append({'declaration':int(key),'source_sha256':sha(p/'actual.go'),'compiler':checked})
  def test(label,s,ptr,field,bad=()):
   (p/'actual.go').write_text(s);obs=json.loads(run(observer,p/'actual.go'));errors=obs['errors']
   assert (not errors if not bad else all(any(t in e for e in errors) for t in bad)),(label,errors)
   graph('index' if not cases else 'sync',p)
   expected={'Local':('B','Log'),'Param':('A','Log'),'Save':(field,'Log'),'Temporary':('A','Log') if ptr else None,'Web':None}
   observations={}
   for fn,member in expected.items():
    real=[a for a in obs['calls']if a['Caller']==fn and a['Name'] in ('Log','ServeHTTP')]
    result=graph('callees',fn,'--file','actual.go');ns={n['id']:n for n in (result['root'],*result['nodes'])}
    edges=[e for e in result['edges']if e['kind']=='calls' and ns[e['to']['id']]['kind']=='method']
    if fn=='Web':assert len(real)==1 and real[0]['Package']=='net/http',(label,real)
    if member:
     assert len(real)==1 and (real[0]['Receiver'],real[0]['Name'])==member,(label,real)
     assert len(edges)==1,(label,fn,result)
     e=edges[0];dst=ns[e['to']['id']]
     assert (dst['qualifiedName'],dst['startLine'],e['line'],e['column'])==('::'.join(member),real[0]['DeclaredLine'],real[0]['Line'],real[0]['Column']),(label,real,e,dst)
     assert any(x['from']==e['from'] and x['to']==e['to'] for x in graph('callers',dst['id'])['edges'])
    else:assert not edges,(label,fn,edges)
    observations[fn]={'compiler':real,'native_targets':[ns[e['to']['id']]['qualifiedName']for e in edges]}
   cases.append({'label':label,'sha256':hashlib.sha256(s.encode()).hexdigest(),'errors':[e.replace(str(w),'$TMP')for e in errors],'observations':observations})
  test('nonaddressable-value',SOURCE,False,'A',('cannot call pointer method Log',))
  ptr=SOURCE.replace('New() A {return A{}}','New() *A {return &A{}}');test('pointer-return',ptr,True,'A')
  test('field-retyped',ptr.replace('tree *A','tree *B'),True,'B');test('restored',ptr,True,'A')
  duplicate="package api\ntype (\n A struct{other int}\n)\n"
  (p/'duplicate.go').write_text(duplicate);obs=json.loads(run(observer,p/'actual.go',p/'duplicate.go'));assert any('redeclared' in e for e in obs['errors']),obs
  graph('sync',p);g=graph('callees','Save','--file','actual.go');assert all(n['name']!='Log'for n in g['nodes'])
  (p/'duplicate.go').unlink();graph('sync',p);assert any(n['name']=='Log' for n in graph('callees','Save','--file','actual.go')['nodes'])
  # A default import name comes from its actual declared package. No path-tail inference.
  ap=w/'alias';ap.mkdir();(ap/'go.mod').write_text('module example.local/subject\n\ngo 1.22\n');sub=ap/'renamed';sub.mkdir();(sub/'dep.go').write_text('package C\ntype Ref int\n')
  aliased='package p\nimport "example.local/subject/renamed"\ntype C struct{}\nfunc(C) F(){}\nfunc User(x C){x.F()}\nvar _ C.Ref\n'
  (ap/'main.go').write_text(aliased)
  code=subprocess.run([go,'build','./...'],cwd=ap,env=env,capture_output=True,text=True);assert code.returncode and ('already declared' in code.stderr or 'redeclar' in code.stderr),code.stderr
  aliasdb=w/'alias.sqlite';run(cli,'--db',aliasdb,'--repo','r','--json','index',ap)
  g=json.loads(run(cli,'--db',aliasdb,'--repo','r','--json','callees','User','--file','main.go'));assert not any(n['name']=='F' for n in g['nodes'])
  csc=next(sdk.glob('sdk/8.*/Roslyn/bincore/csc.dll'));dll=next(sdk.glob('packs/Microsoft.NETCore.App.Ref/8.*/ref/net8.0'));csharp=[]
  for label,mod,ok in [('original-private','',False),('corrected-public','public ',True)]:
   source=fixtures['csharp'].replace('void Log()',mod+'void Log()')
   inp=w/'Svc.cs';inp.write_text(source)
   c=subprocess.run([sdk/'dotnet',csc,'-nologo','-nostdlib','-noconfig','-target:library','-out:'+str(w/'not-run.dll'),*['-r:'+str(x) for x in dll.glob('*.dll')],inp],cwd=w,env=env,capture_output=True,text=True)
   assert (c.returncode==0)==ok and (ok or 'CS0122' in c.stdout),(label,c.stdout)
   cr=w/'csrepo';cr.mkdir(exist_ok=True);(cr/'Svc.cs').write_text(source)
   def cs(*args):return json.loads(run(cli,'--repo','cs','--db',db,'--json',*args))
   cs('index',cr);g=cs('callees','Run','--file','Svc.cs');targets=[n['qualifiedName']for n in g['nodes'] if n['name']=='Log']
   if not ok:assert not targets,targets
   csharp.append({'label':label,'compiler_valid':ok,'native_targets':targets,'source_sha256':sha(inp)})
  return dict(cli_sha256=sha(cli),sdk_probe_sha256=sha(probe),fixture_selector_sha256=sha(HERE/'fixtures.cjs'),duplicate_go_errors=[e.replace(str(w),'$TMP')for e in obs['errors']],go=run(go,'version').strip(),compiler_helper_sha256=sha(HERE/'check.go'),runner_sha256=sha(__file__),roslyn=run(sdk/'dotnet',csc,'-version').strip(),original_go=originals,go_cases=cases,csharp=csharp,alias_conflict=code.stderr.replace(str(w),"$TMP"))
if __name__=='__main__':
 p=argparse.ArgumentParser();[p.add_argument(k,type=Path) for k in ('upstream','go','sdk','cli','sdk_probe','output')];a=p.parse_args()
 r=measure(a.upstream.resolve(),a.go.resolve(),a.sdk.resolve(),a.cli.resolve(),a.sdk_probe.resolve());a.output.write_text(json.dumps(r,indent=2)+'\n');print(len(r['go_cases']),len(r['csharp']))
