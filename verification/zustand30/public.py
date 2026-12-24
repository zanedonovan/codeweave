"""Exact authenticated compiler source bytes: immutable old/new CLI, SQLite and Rust SDK."""
import json,os,sqlite3,subprocess,sys,tempfile
from pathlib import Path
from baseline import fixture,sha,sh,PIN
from controls import cases
H=Path(__file__).resolve().parent
BASIS='zustand-declared-action'; SEM='possible-virtual'
def varint(n):
 o=bytearray()
 while n>=128:o.append((n&127)|128);n>>=7
 o.append(n);return bytes(o)
def field(n,s):return varint((n<<3)|2)+varint(len(s))+s
def snapshot(db):
 with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)as cx:
  return {'revisions':list(cx.execute('SELECT id,revision FROM repo ORDER BY id')),'files':[json.loads(r[0])for r in cx.execute('SELECT data FROM file ORDER BY path')],'edges':list(cx.execute('SELECT src,dst,kind,line,col,provenance FROM edge ORDER BY 1,2,3,4,5,6')),'virtual':list(cx.execute('SELECT src,dst,line,col FROM virtual_site ORDER BY 1,2,3,4'))}
def measure(up,old,cli,probe,compiler,stage=False):
 proof=json.loads(compiler.read_text());selected=cases(up);by={r['case']:r for r in proof['cases']}
 assert proof['controls_sha256']==sha(H/'controls.py')and proof['fixture_selector_sha256']==sha(H/'fixtures.cjs')and proof['driver_sha256']==sha(H/'compiler.py')
 rows=[]
 with tempfile.TemporaryDirectory(prefix='zustand30-public-')as tmp:
  w=Path(tmp);root=w/'src';root.mkdir();db=w/'warm.db'
  def run(exe,*args,input=None,expect=True):
   env={**os.environ,'NO_COLOR':'1','GIT_CONFIG_NOSYSTEM':'1'}
   if exe==old or stage:env['LLVM_PROFILE_FILE']=os.devnull
   p=subprocess.run([exe,*args],input=input,text=True,cwd=w,capture_output=True,env=env,timeout=70)
   assert(p.returncode==0)==expect,(args,p.stderr)
   return p.stdout if expect else p.stderr
  def query(exe,db,*args,ok=True):
   x=run(exe,'--db',db,'--repo','r','--json',*args,expect=ok)
   return json.loads(x)if ok else x
  def write(data):
   for p in root.rglob('*'):
    if p.is_file():p.unlink()
   for p in sorted(root.rglob('*'),key=lambda p:-len(p.parts)):
    if p.is_dir():p.rmdir()
   for p,s in data.items():
    f=root/p;f.parent.mkdir(parents=True,exist_ok=True);f.write_text(s)
  def observe(exe,db,wanted,qualified=True):
   snap=snapshot(db);nodes={n['id']:n for f in snap['files']for n in f['nodes']};edges=[e for f in snap['files']for e in f['edges']]
   def ids(path,name,line=None):
    return [n['id']for n in nodes.values()if n['filePath']==path and n['name']==name and n['kind']=='function'and (line is None or n['startLine']==line)]
   caller='nested/caller.ts'if any(f['path']=='nested/caller.ts'for f in snap['files'])else'caller.ts'
   specs=[(caller,'loginFlow','fetchUser',4),(caller,'hardReset','reset',5),('store.ts','fetchUser','reset',5)]
   found=[]
   for (src,name,target,targetline),want in zip(specs,wanted):
    own=ids(src,name,4 if src=='store.ts'else None);dest=ids('store.ts',target,targetline)
    matches=[e for e in edges if e['kind']=='calls'and e['source']in own and e['target']in dest]
    assert len(matches)==int(want),(name,target,want,matches,[(nodes[x]['qualifiedName'],nodes[x]['startLine'])for x in own+dest])
    if not want:
     # Source or target may genuinely be absent (e.g. unsupported computed
     # member or compiler ownership). Where both exist, require absence in all
     # public directions too, not only a filtered raw edge list.
     if len(own)==len(dest)==1:
      for observed in [query(exe,db,'callees',own[0]),query(exe,db,'callers',dest[0]),query(exe,db,'impact',dest[0],'--depth','1')]:
       assert not any(x['kind']=='calls' and x['from']['id']==own[0] and x['to']['id']==dest[0] for x in observed['edges']),(name,target,observed)
      if qualified:
       sdk=json.loads(run(probe,'callGraph',db,'r',input=json.dumps({'id':own[0],'depth':1})))
       assert not any(x['kind']=='calls' and x['source']==own[0] and x['target']==dest[0] for x in sdk['result']['edges']),(name,target,sdk)
     continue
    e=matches[0];assert len(own)==len(dest)==1
    if qualified:assert e['metadata']['basis']==BASIS and e['metadata']['dispatch']==SEM and e['metadata']['runtimeVerified']is False,e
    identity=(e['source'],e['target'],e.get('line'),e.get('column'))
    def check_cli(q):
     return [x for x in q['edges']if x['kind']=='calls'and (x['from']['id'],x['to']['id'],x.get('line'),x.get('column'))==identity]
    g=query(exe,db,'callees',own[0]);r=query(exe,db,'callers',dest[0]);impact=query(exe,db,'impact',dest[0],'--depth','1')
    for observed in [g,r,impact]:
     match=check_cli(observed);assert len(match)==1,(name,target,observed)
     if qualified:assert match[0].get('semantics')==SEM,match
    if qualified:
     sdk=json.loads(run(probe,'callGraph',db,'r',input=json.dumps({'id':own[0],'depth':1})))
     hits=[x for x in sdk['result']['edges']if x['kind']=='calls'and(x['source'],x['target'],x.get('line'),x.get('column'))==identity]
     assert len(hits)==1 and hits[0].get('semantics')==SEM and sdk['revision']==g['revision'],hits
    found.append({'source':name,'target':target,'source_path':src,'target_path':'store.ts','line':e.get('line'),'column':e.get('column'),'metadata':e['metadata']})
   # No wrong store target even when competing exported same-action names exist.
   for e in edges:
    a=nodes.get(e['source']);b=nodes.get(e['target'])
    if a and b and e['kind']=='calls'and a['filePath']==caller and a['name']in ('loginFlow','hardReset'):
     assert not (b['filePath']=='decoy.ts'and b['name']in('fetchUser','reset')),e
   return found
  data=selected['original-140'][0];write(data)
  base=query(old,db,'index',root);prior=observe(old,db,(False,False,True),False)
  cold=w/'cold.db';cold_report=query(cli,cold,'index',root)
  current=observe(cli,cold,(True,True,True))
  prev=sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True);prev.execute('BEGIN')
  prev_revision=prev.execute('SELECT revision FROM repo').fetchone()[0]
  assert prev_revision==base['revision']
  upgrade=query(cli,db,'sync',root)
  if stage and not upgrade['published']:db=cold
  else:
   assert upgrade['published'] and upgrade['revision']==cold_report['revision'],upgrade
   assert snapshot(db)==snapshot(cold)
  assert prev.execute('SELECT revision FROM repo').fetchone()[0]==prev_revision
  prev.rollback();prev.close()
  assert not query(cli,db,'sync',root)['published']
  for name,(data,accepted,wanted,_)in selected.items():
   assert by[name]['source_sha256']=={p:sh(s)for p,s in data.items()}and by[name]['accepted']==accepted and by[name]['wanted']==list(wanted)
   write(data);pub=query(cli,db,'sync',root);fresh=w/'fresh.db'
   if fresh.exists():fresh.unlink()
   cold_now=query(cli,fresh,'index',root)
   expected=observe(cli,db,wanted)
   assert expected==observe(cli,fresh,wanted)and snapshot(db)==snapshot(fresh)and pub['revision']==cold_now['revision']
   rows.append({'case':name,'source_sha256':by[name]['source_sha256'],'compiler_accepted':accepted,'wanted':list(wanted),'observed':expected,'revision':pub['revision']})
   print(name,'actual warm+fresh public CLI+SDK',len(expected),flush=True)
  data=selected['original-140'][0];write(data);query(cli,db,'sync',root);baseline=snapshot(db)
  # Scoped operation must refuse, preserving old publication while both files are dirty.
  (root/'caller.ts').write_text(data['caller.ts'].replace('await fetchUser()','await fetchUser();await fetchUser()'))
  (root/'store.ts').write_text(data['store.ts'].replace('reset: () => set({})','reset:()=>{const replace=set;replace({})}'))
  err=query(cli,db,'sync',root,'--path','caller.ts',ok=False)
  assert 'full' in err.lower()and snapshot(db)==baseline,err
  write(data);query(cli,db,'sync',root);assert snapshot(db)==baseline
  for path,wanted in [('caller.ts',(False,False,True)),('store.ts',(False,False,False))]:
   artifact=w/'one.scip';artifact.write_bytes(field(2,field(1,path.encode())+field(5,data[path].encode())+bytes([48,1])))
   query(cli,db,'sync',root,'--scip',artifact);observed=observe(cli,db,wanted)
   covered=snapshot(db);blocked=query(cli,db,'sync',root,ok=False)
   assert 'SCIP' in blocked and snapshot(db)==covered
   query(cli,db,'sync',root,'--no-scip-guard');assert snapshot(db)==baseline
   rows.append({'case':'compiler-owned-'+path,'observed':observed,'scip_guard_preserved':True,'artifact_sha256':sha(artifact)})
 return dict(upstream=PIN,source_sha256=proof['source_sha256'],compiler_receipt_sha256=sha(compiler),driver_sha256=sha(__file__),previous_sha256=sha(old),candidate_sha256=sha(cli),sdk_sha256=sha(probe),stage=stage,original_prior=prior,original_candidate=current,upgrade={k:upgrade[k]for k in ('revision','published','extracted','reused')},scoped_rollback=True,warm_fresh_equal=True,cases=rows)
if __name__=='__main__':
 up,old,cli,probe,compiler,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(up,old,cli,probe,compiler,os.environ.get('CW30_PREFLIGHT')=='1')
 out.write_text(json.dumps(m,indent=2)+'\n');print(len(m['cases']),'Zustand authenticated compiler/public/SCIP controls',flush=True)
