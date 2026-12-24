"""Public CLI and read-only Rust SDK on exact Luau compiler/VM source-control bytes."""
import json,os,sqlite3,subprocess,sys,tempfile
from pathlib import Path
from runtime import fixtures,variants,sha,sh,PIN
H=Path(__file__).resolve().parent
def measure(up,old,cli,probe,compiler,preflight=False):
 source,fx=fixtures(up);runtime=json.loads(compiler.read_text())
 assert runtime['fixture_sha256']==sha(H/'fixtures.cjs')and runtime['driver_sha256']==sha(H/'runtime.py')
 proof={r['case']:r for r in runtime['cases']};cases=variants(fx)
 rows=[]
 with tempfile.TemporaryDirectory()as d:
  w=Path(d);root=w/'project';root.mkdir();f=root/'svc.luau';db=w/'project.db'
  def run(exe,*args,input=None,expect=True):
   env={**os.environ,'NO_COLOR':'1','GIT_CONFIG_NOSYSTEM':'1'}
   if exe==old or preflight:env['LLVM_PROFILE_FILE']=os.devnull
   p=subprocess.run([exe,*args],input=input,text=True,cwd=w,capture_output=True,env=env,timeout=60)
   assert(p.returncode==0)==expect,(args,p.stderr)
   return p.stdout if expect else p.stderr
  def query(exe,db,*args,ok=True):
   r=run(exe,'--db',db,'--repo','r','--json',*args,expect=ok)
   return json.loads(r)if ok else r
  def hits(exe,db,caller,wanted):
   g=query(exe,db,'callees',caller)
   nodes={n['id']:n for n in g['nodes']};root=g['root']['id']
   edges=[x for x in g['edges']if x['from']['id']==root and x['kind']=='calls' and nodes[x['to']['id']]['name'].lower()=='log']
   seen=sorted((nodes[x['to']['id']]['qualifiedName'],x.get('semantics'),x.get('line'),x.get('column'))for x in edges)
   assert[(x[0],x[1])for x in seen]==wanted,(caller,seen,wanted)
   if exe==cli:
    r=json.loads(run(probe,'callGraph',db,'r',input=json.dumps({'id':root,'depth':1})))
    by={n['id']:n for n in r['result']['nodes']}
    actual=sorted((by[x['target']]['qualifiedName'],x.get('semantics'),x.get('line'),x.get('column'))for x in r['result']['edges']if x['source']==root and x['kind']=='calls' and by[x['target']]['name'].lower()=='log')
    assert actual==seen and r['revision']==g['revision'],(actual,seen)
    for x in edges:
     reverse=query(cli,db,'callers',x['to']['id'])
     assert any(y['from']==x['from']and y['to']==x['to']and y.get('semantics')==x.get('semantics')for y in reverse['edges'])
   return seen
  def snapshot(db):
   c=sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)
   try:return [[*c.execute(q)]for q in (
    'SELECT id,revision FROM repo ORDER BY id',
    'SELECT id,repo,qname,path FROM node ORDER BY 1,2,3,4',
    'SELECT repo,src,dst,kind,line,col,provenance FROM edge ORDER BY 1,2,3,4,5,6,7',
    'SELECT repo,src,dst,line,col FROM virtual_site ORDER BY 1,2,3,4,5')]
   finally:c.close()
  def possible(k):return[(k,'possible-virtual')]
  base=cases['literal-1970'][0];f.write_text(base)
  query(old,db,'index',root);hits(old,db,'use',[])
  rep=query(cli,db,'sync',root);assert rep['published']or preflight
  if not rep['published']:db=w/'preflight.db';query(cli,db,'index',root)
  assert not query(cli,db,'sync',root)['published']
  for name,(s,valid,_) in cases.items():
   assert proof[name]['source_sha256']==sh(s)
   f.write_text(s);query(cli,db,'sync',root)
   expected={'literal-1970':possible('Logger::log'),'corrected-both':possible('Logger::Log'),'swapped':possible('Other::log')}.get(name,[])
   caller='useLogger'if name in ('literal-2115-invalid-type','corrected-both')else'use'
   out=hits(cli,db,caller,expected)
   row=dict(case=name,source_sha256=sha(f),analyzer_accepted=valid,calls=out)
   if name=='corrected-both':row['otherCalls']=hits(cli,db,'useOther',possible('Other::Log'))
   rows.append(row)
  f.write_text(base);query(cli,db,'sync',root)
  fresh=w/'fresh.db';query(cli,fresh,'index',root);assert snapshot(db)==snapshot(fresh)
  scip=w/'authority.scip';encoded=b'svc.luau';scip.write_bytes(bytes([0x12,2+len(encoded),0x0a,len(encoded)])+encoded)
  query(cli,db,'sync',root,'--scip',scip);hits(cli,db,'use',[])
  assert 'SCIP'in query(cli,db,'sync',root,ok=False)
 return dict(upstream=PIN,source_sha256=runtime['source_sha256'],compiler_receipt_sha256=sha(compiler),driver_sha256=sha(__file__),previous_sha256=sha(old),candidate_sha256=sha(cli),sdk_sha256=sha(probe),preflight=preflight,scip_authority_synthetic=True,warm_fresh_equal=True,cases=rows)
if __name__=='__main__':
 up,old,cli,probe,compiler,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(up,old,cli,probe,compiler,os.environ.get('CW28_PREFLIGHT')=='1')
 out.write_text(json.dumps(m,indent=2)+'\n');print(len(m['cases']),'Luau authored/compiler-matched CLI + SDK controls passed')
