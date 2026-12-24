"""Observe exact prior graph and public call relations before product change."""
import hashlib,json,os,sqlite3,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
def sha(p):
 with open(p,'rb')as f:return hashlib.file_digest(f,'sha256').hexdigest()
def sh(s):return hashlib.sha256(s.encode()).hexdigest()
def fixture(up):
 src=subprocess.check_output(['git','-C',up,'show',PIN+':__tests__/object-literal-methods.test.ts']);return json.loads(subprocess.check_output(['node',H/'fixtures.cjs',up],input=src))
def measure(up,cli):
 fx=fixture(up)
 with tempfile.TemporaryDirectory(prefix='zustand30-old-')as tmp:
  w=Path(tmp);root=w/'src';root.mkdir();db=w/'graph.db'
  for p,s in fx['files'].items():(root/p).write_text(s)
  env={**os.environ,'LLVM_PROFILE_FILE':os.devnull,'NO_COLOR':'1','GIT_CONFIG_NOSYSTEM':'1'}
  def query(*args):
   p=subprocess.run([cli,'--db',db,'--repo','r','--json',*args],cwd=w,env=env,capture_output=True,text=True,timeout=60);assert p.returncode==0,p.stderr;return json.loads(p.stdout)
  query('index',root)
  con=sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)
  try:files=[json.loads(r[0])for r in con.execute('SELECT data FROM file ORDER BY path')]
  finally:con.close()
  ns={n['id']:n for f in files for n in f['nodes']};actions={}
  for n in ns.values():
   if n['kind']=='function'and (n['filePath'],n['name'])in {('store.ts','fetchUser'),('store.ts','reset'),('caller.ts','loginFlow'),('caller.ts','hardReset')}:
    assert n['name']not in actions;actions[n['name']]=n
  assert set(actions)=={'fetchUser','reset','loginFlow','hardReset'},actions
  rows=[];refs=[]
  for f in files:
   for e in f['edges']:
    if e['kind']=='calls' and e['source']in ns and e['target']in ns and ns[e['source']]['name']in actions and ns[e['target']]['name']in ('fetchUser','reset'):
     rows.append({'source':ns[e['source']]['name'],'target':ns[e['target']]['name'],'source_path':ns[e['source']]['filePath'],'target_path':ns[e['target']]['filePath'],'line':e.get('line'),'column':e.get('column'),'metadata':e.get('metadata')})
   for r in f['references']:
    n=ns.get(r['fromNodeId']);
    if n and n['name']in actions:refs.append({'source':n['name'],'file':f['path'],'name':r['referenceName'],'kind':r['referenceKind'],'line':r['line'],'column':r['column']})
  requested=[('loginFlow','fetchUser'),('hardReset','reset'),('fetchUser','reset')];actual=[]
  for sender,target in requested:
   g=query('callees',actions[sender]['id']);r=query('callers',actions[target]['id'])
   callee=any(e['kind']=='calls'and e['from']['id']==actions[sender]['id']and e['to']['id']==actions[target]['id']for e in g['edges'])
   caller=any(e['kind']=='calls'and e['from']['id']==actions[sender]['id']and e['to']['id']==actions[target]['id']for e in r['edges'])
   raw=any(x['source']==sender and x['target']==target for x in rows);assert raw==callee==caller,(sender,target,raw,callee,caller)
   actual.append({'source':sender,'target':target,'present':raw})
  return dict(upstream=PIN,file=fx['file'],line=140,expect_sites=5,source_sha256=fx['source_sha256'],fixture_selector_sha256=sha(H/'fixtures.cjs'),source_bytes_sha256={p:sh(s)for p,s in fx['files'].items()},driver_sha256=sha(__file__),cli_sha256=sha(cli),actual=actual,calls=rows,refs=refs)
if __name__=='__main__':
 up,cli,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(up,cli);out.write_text(json.dumps(m,indent=2)+'\n');print(m['actual'])
