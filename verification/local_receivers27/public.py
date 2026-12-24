"""Exact prior/port public CLI and Rust SDK queries over the inert source cohort."""
import hashlib,json,os,sqlite3,subprocess,sys,tempfile
from pathlib import Path
from runtime import sha,PIN
H=Path(__file__).resolve().parent
def sh(s):return hashlib.sha256(s.encode()).hexdigest()
def measure(up,old,cli,probe,compiler,preflight=False):
 source=subprocess.check_output(['git','-C',up,'show',PIN+':__tests__/resolution.test.ts'])
 assert hashlib.sha256(source).hexdigest()=='ed1ba17aa8a0cf147176d820688ee300528272cd55a160c23a030c818884ec99'
 fx=json.loads(subprocess.check_output(['node',H/'fixtures.cjs',up],input=source))
 runtime=json.loads(compiler.read_text())
 assert runtime['source_sha256']==hashlib.sha256(source).hexdigest() and runtime['selector_sha256']==sha(H/'fixtures.cjs') and runtime['driver_sha256']==sha(H/'runtime.py')
 proof={r['case']:r for r in runtime['cases']}
 rows=[]
 with tempfile.TemporaryDirectory()as d:
  w=Path(d)
  def run(exe,*args,input=None,expect=True):
   env={**os.environ,'NO_COLOR':'1','GIT_CONFIG_NOSYSTEM':'1'}
   if exe==old or preflight:env['LLVM_PROFILE_FILE']=os.devnull
   p=subprocess.run([exe,*args],input=input,text=True,cwd=w,capture_output=True,env=env,timeout=60)
   assert(p.returncode==0)==expect,(args,p.stderr)
   return p.stdout if expect else p.stderr
  def query(exe,db,*args,ok=True):
   r=run(exe,'--db',db,'--repo','r','--json',*args,expect=ok)
   return json.loads(r)if ok else r
  def calls(exe,db,caller,expected=None):
   g=query(exe,db,'callees',caller)
   nodes={n['id']:n for n in g['nodes']};root=g['root']['id']
   edges=[x for x in g['edges']if x['from']['id']==root and x['kind']=='calls' and nodes[x['to']['id']]['name']=='log']
   observed=sorted((nodes[x['to']['id']]['qualifiedName'],x.get('semantics'),x.get('line'),x.get('column'))for x in edges)
   if expected is not None:assert [(x[0],x[1])for x in observed]==expected,(caller,observed,expected,g)
   if exe==cli:
    r=json.loads(run(probe,'callGraph',db,'r',input=json.dumps({'id':root,'depth':1})))
    by={x['id']:x for x in r['result']['nodes']}
    actual=sorted((by[x['target']]['qualifiedName'],x.get('semantics'),x.get('line'),x.get('column'))for x in r['result']['edges']if x['source']==root and x['kind']=='calls' and by[x['target']]['name']=='log')
    assert actual==observed and r['revision']==g['revision'],(actual,observed,r,g)
    for x in edges:
     reverse=query(exe,db,'callers',x['to']['id'])
     assert any(y['from']==x['from']and y['to']==x['to']and y['line']==x['line']and y['column']==x['column']and y.get('semantics')==x.get('semantics')for y in reverse['edges'])
   return observed
  def snapshot(db):
   con=sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)
   try:return [[*con.execute(q)]for q in (
    'SELECT id,revision FROM repo ORDER BY id',
    'SELECT id,repo,qname,path FROM node ORDER BY 1,2,3,4',
    'SELECT repo,src,dst,kind,line,col,provenance FROM edge ORDER BY 1,2,3,4,5,6,7',
    'SELECT repo,src,dst,line,col FROM virtual_site ORDER BY 1,2,3,4,5')]
   finally:con.close()
  def preserved_new(db,caller):
   con=sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)
   try:f=json.loads(con.execute("select data from file where repo='r'").fetchone()[0]);nodes={n['id']:n['qualifiedName']for n in f['nodes']}
   finally:con.close()
   got=[(e['line'],e['column'])for e in f['edges']if e['kind']=='instantiates' and nodes[e['source']]==caller and nodes[e['target']]=='Logger']
   assert got==[(7,7)],got
  def possible(name):return[(name,'possible-virtual')]
  for i,(k,v)in enumerate(fx.items()):
   p=w/str(i);p.mkdir();f=p/v['file'];f.write_text(v['src']);db=w/(str(i)+'.db')
   assert proof[k]['sha256']==sha(f)
   is_ruby=v['file'].endswith('.rb');typed=k=='Dart (T f(U x))'
   caller='run'if k=='Ruby literal'else 'useIt'if typed else 'use'
   query(old,db,'index',p);calls(old,db,caller,[])
   report=query(cli,db,'sync',p);assert report['published']or preflight
   if not report['published']:db=w/(str(i)+'-preflight.db');query(cli,db,'index',p)
   assert not query(cli,db,'sync',p)['published']
   row=dict(case=k,origin=v['origin'],line=v['line'],source_sha256=sha(f),runtime=proof[k]['observed'],calls=calls(cli,db,caller,possible('Logger::log')))
   if typed:row['otherCalls']=calls(cli,db,'useOther',possible('Other::log'))
   if is_ruby:preserved_new(db,caller);row['instantiationPreserved']=True
   variants=[]
   if is_ruby:
    variants=[
      ('customConstructorSha256',v['src'].replace('class Logger\n','class Other\n  def log; 2; end\nend\nclass Logger\n  def self.new; Other.new; end\n'),[]),
      ('rebindSha256','class Other\n  def log; 2; end\nend\n'+v['src'].replace('  lg.log','  lg = Other.new\n  lg.log'),[])]
   elif typed:
    variants=[
      ('declaredTypeChangedSha256',v['src'].replace('useIt(Logger lg)','useIt(Other lg)'),possible('Other::log')),
      ('nullableSourceSha256',v['src'].replace('Logger lg','Logger? lg'),[])]
   else:
    variants=[
      ('incompatibleRebindSha256',v['src'].replace('var lg = Logger();','var lg = Logger(); lg = Other();')+'\nclass Other { int log() { return 2; } }\n',[]),
      ('wrongConstructorAritySha256',v['src'].replace('var lg = Logger()','var lg = Logger(7)'),[]),
      ('differentReceiverSha256',v['src'].replace('return lg.log();','return Other.log();')+'\nclass Other { static int log() { return 2; } }\n',None),
      ('genericMethodSha256',v['src'].replace('int log()','int log<T>()'),[])]
   row['changes']=[]
   for label,variant,expected in variants:
    assert proof[k][label]==sh(variant),(k,label)
    f.write_text(variant);assert query(cli,db,'sync',p)['published']
    seen=calls(cli,db,caller,expected)
    if expected is None:assert all(x[0]!='Logger::log'for x in seen),seen
    row['changes'].append(dict(source_sha256=sha(f),control=label,calls=seen))
   f.write_text(v['src']);query(cli,db,'sync',p)
   fresh=w/(str(i)+'-fresh.db');query(cli,fresh,'index',p)
   assert snapshot(db)==snapshot(fresh)
   scip=w/'coverage.scip';encoded=v['file'].encode();scip.write_bytes(bytes([0x12,2+len(encoded),0x0a,len(encoded)])+encoded)
   query(cli,db,'sync',p,'--scip',scip);calls(cli,db,caller,[])
   assert 'SCIP' in query(cli,db,'sync',p,ok=False)
   rows.append(row)
 return dict(upstream=PIN,source_sha256=hashlib.sha256(source).hexdigest(),driver_sha256=sha(__file__),compiler_receipt_sha256=sha(compiler),selector_sha256=sha(H/'fixtures.cjs'),previous_sha256=sha(old),candidate_sha256=sha(cli),sdk_sha256=sha(probe),preflight=preflight,scip_authority_synthetic=True,warm_fresh_equal=True,cases=rows)
if __name__=='__main__':
 up,old,cli,probe,compiler,out=map(lambda p:Path(p).resolve(),sys.argv[1:])
 res=measure(up,old,cli,probe,compiler,os.environ.get('CW27_PREFLIGHT')=='1')
 out.write_text(json.dumps(res,indent=2)+'\n');print(len(res['cases']),'actual CLI/SDK receiver controls passed')
