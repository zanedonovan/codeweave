"""Published graph/CLI and SDK checks on exactly compiler-bound fixture bytes."""
import json,os,sqlite3,subprocess,sys,tempfile
from pathlib import Path
from compiler import sha,sh,PIN
from fixtures import variants
H=Path(__file__).resolve().parent
BASIS='scoped-factory-result'
def measure(old,compiler,cli=None,probe=None,preflight=False):
 c=json.loads(compiler.read_text());assert c['fixture_sha256']==sha(H/'fixtures.py') and c['driver_sha256']==sha(H/'compiler.py')
 actual={x['case']:x for x in c['cases']};cases=variants();assert actual.keys()==cases.keys();rows=[]
 with tempfile.TemporaryDirectory(prefix='factory-chain29-public-')as tmp:
  w=Path(tmp);root=w/'repo';root.mkdir();paths=set()
  def put(data):
   for p in paths-set(data):(root/p).unlink()
   paths.clear();paths.update(data)
   for p,s in data.items():f=root/p;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(s)
  def run(exe,*args,input=None,expect=True):
   env={**os.environ,'NO_COLOR':'1','GIT_CONFIG_NOSYSTEM':'1'}
   if exe==old or preflight:env['LLVM_PROFILE_FILE']=os.devnull
   p=subprocess.run([exe,*args],input=input,text=True,cwd=w,capture_output=True,env=env,timeout=60)
   assert (p.returncode==0)==expect,(args,p.stderr)
   return p.stdout if expect else p.stderr
  def query(exe,db,*args,ok=True):
   v=run(exe,'--db',db,'--repo','r','--json',*args,expect=ok);return json.loads(v)if ok else v
  def archive(db):
   con=sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)
   try:return[json.loads(r[0])for r in con.execute('SELECT data FROM file ORDER BY path')]
   finally:con.close()
  def hits(exe,db,member):
   files=archive(db);nodes={n['id']:n for f in files for n in f['nodes']};roots=[n for n in nodes.values()if n['name']=='caller'];assert len(roots)==1;owner=roots[0]['id'];stem='draw' if member and member.endswith('draw') else 'work'
   raw=[]
   for f in files:
    for e in f['edges']:
     if e['source']==owner and e['kind']=='calls' and nodes[e['target']]['name'].lower()in ('work','draw'):
      assert e['metadata']['basis']==BASIS,(member,e);raw.append((nodes[e['target']]['qualifiedName'],e['line'],e['column'],e['metadata']['basis']))
   q=query(exe,db,'callees',owner);n={x['id']:x for x in q['nodes']}
   callsites=sorted((n[e['to']['id']]['qualifiedName'],e['line'],e['column'])for e in q['edges']if e['from']['id']==owner and e['kind']=='calls' and n[e['to']['id']]['name'].lower()in ('work','draw'))
   assert callsites==sorted(x[:3]for x in raw),(callsites,raw)
   if probe and exe==cli:
    g=json.loads(run(probe,'callGraph',db,'r',input=json.dumps({'id':owner,'depth':1})));gn={x['id']:x for x in g['result']['nodes']}
    sdk=sorted((gn[e['target']]['qualifiedName'],e['line'],e['column'])for e in g['result']['edges']if e['source']==owner and e['kind']=='calls'and gn[e['target']]['name'].lower()in ('work','draw'))
    assert sdk==callsites and g['revision']==q['revision'],(sdk,callsites)
   return sorted(raw)
  def snapshot(db):
   con=sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)
   try:return [[*con.execute(q)]for q in ('SELECT id,revision FROM repo ORDER BY 1','SELECT id,repo,qname,path,data FROM node ORDER BY 1,2,3,4','SELECT repo,src,dst,kind,line,col,provenance FROM edge ORDER BY 1,2,3,4,5,6,7')]
   finally:con.close()
  old_hits={}
  for i,(name,(data,valid,member,wanted))in enumerate(cases.items()):
   assert actual[name]['source_sha256']=={p:sh(s)for p,s in data.items()}
   put(data);db=w/f'old{i}.db';query(old,db,'index',root);old_hits[name]=hits(old,db,member)
   if cli is None:rows.append({'case':name,'compiler_accepted':valid,'expected_graph_member':wanted,'prior_calls':old_hits[name]})
  # The actual original defects are required to reproduce before any acceptance.
  assert not old_hits['go-pointer-embedded-value'] and not old_hits['go-value-embedded-value']
  assert old_hits['go-pointer-result'] and old_hits['go-ordinary-args'] and old_hits['rust-ordinary-args']
  for name in ('go-missing-factory-arg','go-missing-member-arg','rust-missing-factory-arg','rust-missing-member-arg'):
   assert old_hits[name],name
  if cli:
   put(cases['go-pointer-embedded-value'][0]);db=w/'warm.db';query(old,db,'index',root);rep=query(cli,db,'sync',root);assert rep['published']or preflight
   if not rep['published']:db=w/'preflight.db';query(cli,db,'index',root)
   assert not query(cli,db,'sync',root)['published']
   for i,(name,(data,valid,member,wanted))in enumerate(cases.items()):
    put(data);query(cli,db,'sync',root);got=hits(cli,db,member);expected=[]if wanted is None else[wanted];assert [x[0]for x in got]==expected,(name,got,expected)
    fresh=w/f'fresh{i}.db';query(cli,fresh,'index',root);assert snapshot(db)==snapshot(fresh),name
    rows.append({'case':name,'compiler_accepted':valid,'expected_graph_member':wanted,'prior_calls':old_hits[name],'candidate_calls':got,'warm_fresh_equal':True})
   # Source/target compiler-owned suppression, with a second explicit file.
   split=cases['go-split-pointer-embedding'][0];assert actual['go-split-pointer-embedding']['source_sha256']=={p:sh(s)for p,s in split.items()}
   put(split);query(cli,db,'sync',root);assert [x[0]for x in hits(cli,db,'Base::Work')]==['Base::Work']
   for file in ('consumer.go','provider.go','factory.go','embedding.go'):
    scip=w/(file+'.scip');b=file.encode();scip.write_bytes(bytes([0x12,len(b)+2,0x0a,len(b)])+b);authority=w/(file+'.db');query(cli,authority,'index',root);query(cli,authority,'sync',root,'--scip',scip)
    if file=='consumer.go':assert not any((e.get('metadata')or{}).get('basis')==BASIS for f in archive(authority)for e in f['edges'])
    else:assert not hits(cli,authority,'Base::Work')
    save=snapshot(authority);assert 'SCIP'in query(cli,authority,'sync',root,ok=False);assert snapshot(authority)==save
   put({k:v for k,v in split.items()if k!='embedding.go'});query(cli,db,'sync',root);assert not hits(cli,db,'Base::Work')
   put(split);query(cli,db,'sync',root);assert [x[0]for x in hits(cli,db,'Base::Work')]==['Base::Work'];fresh=w/'fresh-restore.db';query(cli,fresh,'index',root);assert snapshot(db)==snapshot(fresh)
 return dict(upstream=PIN,driver_sha256=sha(__file__),fixture_sha256=sha(H/'fixtures.py'),compiler_receipt_sha256=sha(compiler),previous_sha256=sha(old),candidate_sha256=sha(cli)if cli else None,sdk_sha256=sha(probe)if probe else None,preflight=preflight,scip_authority_synthetic=bool(cli),cases=rows)
if __name__=='__main__':
 if len(sys.argv)==4:
  old,compiler,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(old,compiler)
 else:
  old,compiler,cli,probe,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(old,compiler,cli,probe,os.environ.get('CW29_PREFLIGHT')=='1')
 out.write_text(json.dumps(m,indent=2)+'\n');print(len(m['cases']),'actual existing/candidate graph controls')
