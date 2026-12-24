"""Actual Kotlin source authority/public retraction and migration, using the
real official producer's separately retained private indexes. No original score.
"""
import argparse,hashlib,json,os,shutil,sqlite3,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
OLD='91dbbdd37234f2e037fae4c7ce2e65e732ece18f30310ad2830beb0e29266c16';PAY='scip-java maven . . ledger/Wallet#pay().'
OWNERS=['fromWallet','fromPeer','fromLabel','fromNew','fromTop','held','fields','indirect','unicode','ordinary']
def sha(p):
 with Path(p).open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def read(p):return json.loads(Path(p).read_bytes())
def measure(old,new,b,stage=False):
 old,new,b=map(lambda p:Path(p).resolve(),(old,new,b));assert sha(old)==OLD;candidate=sha(new)
 c=read(b/'compiler.json');prior=read(b/'baseline.json');moved=read(b/'producer-followup.json')
 assert c['producer_sha256']==sha(H/'produce.py')and c['decoder_source_sha256']==sha(H/'Artifacts.java')and prior['driver_sha256']==sha(H/'baseline.py')and moved['driver_sha256']==sha(H/'produce_followup.py')
 assert prior['cli_sha256']==OLD and prior['actual_legacy_defect_reproduced']is True and prior['compiler_receipt_sha256']==moved['previous_actual_compiler_receipt_sha256']==sha(b/'compiler.json') and moved['actual_old_baseline_sha256']==sha(b/'baseline.json')
 assert all(x['rc']==0 for x in c['actual_compiler_runs']+moved['actual_compiler_runs'])and sha(b/'compiler.scip')==prior['original_artifact_sha256'] and sha(b/'altered.scip')==prior['altered_artifact_sha256']
 for x in moved['actual_cases']:assert sha(b/(x['label']+'.scip'))==x['artifact_sha256']
 for n,h in c['fixture_sha256'].items():assert sha(H/'fixture'/n)==h
 genuine={tuple(p[k]for k in ('path','name','kind','line','end','symbol'))for p in prior['actual_legacy']['genuine']['pins']};assert len(genuine)==20
 negative={p for p in genuine if p[-1]!=PAY};assert len(negative)==19
 genuine_public={name:{tuple(e)for e in v}for name,v in prior['actual_legacy']['genuine']['public_scip_relations'].items()}
 negative_public={n:{e for e in v if e[:4]!=('ledger/Wallet.kt','pay','method',4)}for n,v in genuine_public.items()}
 checks=[];observed={}
 def check(name,value):assert value,name;checks.append(name)
 def show(x):return {k:sorted(v)for k,v in x.items()}
 with tempfile.TemporaryDirectory(prefix='cw-kotlin31-public-',dir='/tmp')as t:
  t=Path(t);root=t/'project';shutil.copytree(H/'fixture',root)
  env_base=dict(os.environ)
  def cmd(exe,db,*args,ok=True):
   env=dict(env_base)
   if exe==old:env['LLVM_PROFILE_FILE']=os.devnull
   p=subprocess.run([exe,'--repo','r','--db',db,*args],capture_output=True,timeout=60,env=env)
   if ok:assert p.returncode==0,p.stderr.decode(errors='replace')[-1200:];return json.loads(p.stdout)
   assert p.returncode!=0;return p.stderr.decode(errors='replace')
  def graph(db):
   fields={'repo':'id,revision','node':'id,path,name,kind,start_line,end_line,scip,data','ref':'src,kind,line,col,scip','edge':'src,dst,kind,line,col,provenance'}
   with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
    q={k:c.execute(f'SELECT {v} FROM {k} ORDER BY {v}').fetchall()for k,v in fields.items()}
   assert len({n[0]for n in q['node']})==len(q['node']);return q
  def ids(db):return {(x[1],x[2],x[3],x[4],x[5],x[6])for x in graph(db)['node']if x[6]is not None}
  def raw(db):
   g=graph(db);by={x[0]:(x[1],x[2],x[3],x[4])for x in g['node']}
   return {(by[src],kind,l,col,symbol)for src,kind,l,col,symbol in g['ref']if symbol is not None}
  def calls(exe,db,names=OWNERS):
   out={}
   for name in names:
    x=cmd(exe,db,'callees',name);by={n['id']:n for n in x['nodes']};rootid=x['root']['id']
    out[name]={(by[e['to']['id']]['filePath'],by[e['to']['id']]['name'],by[e['to']['id']]['kind'],by[e['to']['id']]['startLine'],e['kind'],e.get('line'),e.get('column'))for e in x['edges']if e['from']['id']==rootid and e['provenance']=='scip'}
   return out
  def put(exe,db,op,name):return cmd(exe,db,op,root,'--scip',b/name)
  warm=t/'warm.db'
  if stage:
   put(new,warm,'index','altered.scip');check('stage same-epoch fresh candidate altered source certificate',ids(warm)==negative)
  else:
   old_result=put(old,warm,'index','altered.scip');check('old real shifted archive retains old defect',ids(warm)==genuine and calls(old,warm)==genuine_public)
   pinned=sqlite3.connect(f'file:{warm}?mode=ro',uri=True);pinned.execute('BEGIN');held=pinned.execute('select scip from node where path=? and name=? and start_line=?',('ledger/Wallet.kt','pay',4)).fetchone();check('old pinned reader sees actual old wrong pin',held==(PAY,))
   upgraded=put(new,warm,'sync','altered.scip');check('actual old to new same-input epoch republication',upgraded['published'] and upgraded['revision']!=old_result['revision'])
   check('old pinned reader retained previous bytes',pinned.execute('select scip from node where path=? and name=? and start_line=?',('ledger/Wallet.kt','pay',4)).fetchone()==held);pinned.close()
  check('shifted role1 definition retracted only exact wrong pin',ids(warm)==negative)
  check('shifted exact public target retracted without crossed overload',calls(new,warm)==negative_public)
  observed['shifted']=show(calls(new,warm));rr=raw(warm)
  check('raw compiler reference remains despite missing pin',any(n[1]=='fromWallet' and k=='calls'and l==5 and col==39 and s==PAY for n,k,l,col,s in rr))
  check('actual held method value reference not an ordinary call',any(n[1]=='held' and k=='references'and s==PAY for n,k,l,col,s in rr)and not any(n[1]=='held'and k=='calls'for n,k,l,col,s in rr))
  check('actual field getter and constructor evidence not calls',not any(n[1]in ('fields','indirect')and k=='calls'for n,k,l,col,s in rr) and not any(n[1]=='fromNew'and '`<init>`'in s and k=='calls'for n,k,l,col,s in rr))
  check('actual unknown Unicode line not positively guessed',not any(n[1]=='unicode'for n,k,l,col,s in rr))
  fresh=t/'shifted-fresh.db';put(new,fresh,'index','altered.scip');check('shifted warm/fresh exact persisted graph',graph(warm)==graph(fresh));check('shifted identical no-op',not put(new,warm,'sync','altered.scip')['published'])
  check('genuine role1 restoration publishes',put(new,warm,'sync','compiler.scip')['published']);check('genuine exactly twenty observed pins including same-row canonical overloads',ids(warm)==genuine)
  check('genuine references exact public and overload call identity',calls(new,warm)==genuine_public);observed['genuine']=show(calls(new,warm));check('all raw refs identical under role1 location-only update',raw(warm)==rr)
  fresh=t/'genuine-fresh.db';put(new,fresh,'index','compiler.scip');check('genuine warm/fresh equal',graph(warm)==graph(fresh));check('genuine no-op',not put(new,warm,'sync','compiler.scip')['published'])
  before=graph(warm);p=root/'ledger/Wallet.kt';original=p.read_bytes();p.write_bytes(original.replace(b'package ledger\n\n',b'package ledger\n\n\n',1));mv=next(x for x in moved['actual_cases']if x['label']=='moved');check('moved source exact compiled fixture bytes',all(sha(root/n)==h for n,h in mv['fixture_sha256'].items()))
  error=cmd(new,warm,'sync',root,'--scip',b/'compiler.scip',ok=False);check('stale compiler text/source refused and old publication preserved','stale SCIP' in error and graph(warm)==before)
  check('authentic regenerated moved source published',put(new,warm,'sync','moved.scip')['published']);expected_moved={(path,name,kind,l+(path=='ledger/Wallet.kt'),end+(path=='ledger/Wallet.kt'),sym)for path,name,kind,l,end,sym in genuine};check('all moved identities exact new declaration rows',ids(warm)==expected_moved)
  pm={owner:{(path,name,kind,l+(path=='ledger/Wallet.kt'),edge,sl,col)for path,name,kind,l,edge,sl,col in v}for owner,v in genuine_public.items()};check('moved public exact target locations',calls(new,warm)==pm);observed['moved']=show(calls(new,warm))
  fresh=t/'moved-fresh.db';put(new,fresh,'index','moved.scip');check('moved warm/fresh equal',graph(warm)==graph(fresh));check('moved no-op',not put(new,warm,'sync','moved.scip')['published'])
  check('explicit authority removal publishes',cmd(new,warm,'sync',root,'--no-scip-guard')['published']);check('authority removed no leftover compiler pins or raw refs',not ids(warm) and not raw(warm))
  fresh=t/'no-authority-fresh.db';cmd(new,fresh,'index',root);check('authority-removed warm/fresh equal',graph(warm)==graph(fresh));check('authentic authority restore publishes',put(new,warm,'sync','moved.scip')['published']);check('restored moved source exact graph',graph(warm)==graph(t/'moved-fresh.db'))
  # Separate real compiler-observed default and dotted package owner shapes.
  root=t/'owner-forms';shutil.copytree(H/'fixture-owner-forms',root);form=next(x for x in moved['actual_cases']if x['label']=='owner-forms');check('owner forms actual SDK fixture identities',all(sha(root/n)==h for n,h in form['fixture_sha256'].items()))
  db=t/'owner-forms.db';put(new,db,'index','owner-forms.scip');check('all six exact actual package/class/method forms', {p[-1]for p in ids(db)}==set(form['ordinary_owner_forms']))
  z=calls(new,db,['topPlain','topExtra']);check('actual package owner calls to exact class method',any(e[1]=='get' and e[0]=='Plain.kt' and e[4]=='calls'for e in z['topPlain'])and any(e[1]=='get' and e[0]=='ledger/nested/Extra.kt'and e[4]=='calls'for e in z['topExtra']));observed['owner_forms']=show(z)
  check('same source/binary identity',sha(old)==OLD and sha(new)==candidate)
 return dict(previous_cli_sha256=OLD,candidate_cli_sha256=candidate,stage=stage,artifact_receipt_sha256=sha(b/'compiler.json'),baseline_sha256=sha(b/'baseline.json'),followup_receipt_sha256=sha(b/'producer-followup.json'),script_sha256=sha(__file__),checks=checks,source_cases=observed,scope='Actual compiler-backed authored Kotlin CLI and SQLite navigation, genuine source and separately one-field altered role1 range. No original denominator or runtime execution claim.')
if __name__=='__main__':
 p=argparse.ArgumentParser();[p.add_argument(n,type=Path)for n in ('old','new','artifacts','out')];p.add_argument('--stage',action='store_true');a=p.parse_args();r=measure(a.old,a.new,a.artifacts,a.stage);a.out.write_text(json.dumps(r,indent=2)+'\n');print('Kotlin actual public controls',len(r['checks']),flush=True)
