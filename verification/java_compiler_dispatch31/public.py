"""Real compiler-derived possible Java navigation: stage or exact epoch migration.

Preserves actual SCIP refs; the crossed artifact is explicitly NOT official output.
"""
import argparse,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
from baseline import H,OLD,GRAPH,SCIP,fixture,digest,sha
from handoff import FIXTURE
BASELINE='fd5f773c3c6dfec869d8e6109532e1820a305170de5a62cd48db07487dff4b76'
HANDOFF='05a4285091d03347824c1698b0fdfac9a5efacbd4c4f88fae171ab7eee8c17aa'
PREFIX='scip-java maven . . '
BASIS='java:scip-implementation-candidate'

def check(up,old,new,graph,scip,artifacts,handoff,fixtures,out,stage,shared_handoff=None):
 assert sha(old)==OLD and sha(artifacts/'baseline.json')==BASELINE and sha(handoff/'handoff.json')==HANDOFF and sha(fixtures)==FIXTURE
 previous=json.loads((artifacts/'baseline.json').read_bytes());hand=json.loads((handoff/'handoff.json').read_bytes())
 assert all(x['rc']==0 for x in hand['actual_compiler_runs'])
 for row in hand['cases']:assert sha(handoff/(row['name']+'.scip'))==row['artifact_sha256']
 assert sha(handoff/'crossed.scip')==hand['counterfactual']['altered_sha256'] and not hand['counterfactual']['authentic_producer_artifact']
 original=fixture(up);moved={p:(b'// moved declaration line\n'+s if p=='DbStore.java'else s)for p,s in original.items()}
 assert sha(artifacts/'original.scip')==hand['counterfactual']['original_sha256']
 assert previous['genuine_old_missing_two_confirmed'] and previous['new_original_credit']==0
 for row in previous['cases']:
  assert sha(artifacts/(row['case']+'.scip'))==row['artifact_sha256']
  source=moved if row['case']=='moved' else original
  assert {p:digest(s)for p,s in source.items()}==row['source_sha256']
 checks=[];observations={};hashes={k:sha(p)for k,p in [('old',old),('new',new),('graph',graph),('scip',scip)]}
 def test(name,cond):
  assert cond,name
  checks.append(name)
 def command(exe,db,*args,ok=True):
  env={**os.environ};
  if exe==old:env['LLVM_PROFILE_FILE']=os.devnull
  z=subprocess.run([exe,'--repo','r','--db',db,'--json',*args],capture_output=True,timeout=60,env=env)
  if not ok:assert z.returncode!=0;return z.stderr.decode(errors='replace')
  assert z.returncode==0,(args,z.stderr.decode(errors='replace')[-1000:]);return json.loads(z.stdout)
 def probe(exe,args,data):
  z=subprocess.run([exe,*args],input=json.dumps(data).encode(),capture_output=True,timeout=60)
  assert z.returncode==0,z.stderr.decode(errors='replace')[-1000:];return json.loads(z.stdout)
 def state(db):
  with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)as cx:
   columns={'repo':'id,revision','node':'id,path,name,kind,start_line,scip,data','edge':'src,dst,kind,line,col,provenance','ref':'src,kind,line,col,scip','virtual_site':'src,dst,line,col','direct_call_site':'src,dst,line,col,certified','file':'path,data,source'}
   result={k:cx.execute(f'select {v} from {k} order by {v}').fetchall()for k,v in columns.items()}
   # Snapshot source retention and ordinary direct-call certificate are separate.
   assert all(r[2] is None for r in result['file']);return result
 def publish(exe,db,op,root,artifact=None,drop=False):
  return command(exe,db,op,root,*(['--scip',artifact]if artifact else[]),*(['--no-scip-guard']if drop else[]))
 def installed(root,data):
  for p,s in data.items():
   dest=root/p;dest.parent.mkdir(parents=True,exist_ok=True);dest.write_bytes(s)
 def facts(db):
  s=state(db);by={r[0]:r[5]for r in s['node']};rows=[]
  for p,raw,_ in s['file']:
   for e in json.loads(raw)['edges']:
    if (e.get('metadata') or {}).get('basis')==BASIS:
     assert e['metadata']['derivedFrom']=='scip'and e['metadata']['runtimeVerified']is False and e['metadata']['dispatch']=='possible-virtual'
     rows.append((by[e['source']],by[e['target']],e['line'],e['column'],e['source'],e['target']))
  return s,rows
 def exact(db,label,want,check_public=True):
  s,rows=facts(db);got={(a,b)for a,b,*_ in rows}
  test(label+' exact compiler candidate identities',got==want and len(rows)==len(want))
  def matching(edges,a,b):return [e for e in edges if e['kind']=='calls' and e['from']['id']==a and e['to']['id']==b]
  if check_public:
   lg=probe(scip,[],{'operation':'graph','archive':str(db),'repo':'r'})
   for sym1,sym2,l,c,a,b in rows:
    test(label+' exact stored qualifier '+sym1, (a,b,l,c)in s['virtual_site'] and (a,b,'calls',l,c,'heuristic')in s['edge'] and not any(x[:4]==(a,b,l,c)and x[4]for x in s['direct_call_site']))
    test(label+' LocalGraph qualifier '+sym1,len([e for e in lg['edges']if e['source']==a and e['target']==b and e['kind']=='calls'and e.get('semantics')=='possible-virtual'and e['line']==l and e['column']==c])==1)
    for op,node,args in [('callees',a,[]),('callers',b,[]),('impact',b,['--depth','1'])]:
     q=command(new,db,op,node,*args);matches=matching(q['edges'],a,b)
     test(label+' '+op+' '+sym1,len(matches)==1 and matches[0].get('semantics')=='possible-virtual'and matches[0]['line']==l and matches[0]['column']==c)
    q=probe(graph,['callGraph',db,'r'],{'id':a,'depth':1});matches=[e for e in q['result']['edges']if e['source']==a and e['target']==b and e['kind']=='calls']
    test(label+' SDK callGraph '+sym1,len(matches)==1 and matches[0].get('semantics')=='possible-virtual')
  observations[label]={'candidates':[list(r[:4])for r in rows],'revision':s['repo'][0][1],'compiler_ref_count':sum(r[-1]is not None for r in s['ref'])}
  return s
 expected={(PREFIX+'Store#'+t,PREFIX+'DbStore#'+t) for t in ('list().','list(+1).')}
 typed={(PREFIX+'api/Port#'+t,PREFIX+'impl/Driver#'+t) for t in ('read().','read(+1).','stop().')}
 with tempfile.TemporaryDirectory(prefix='cw-java-dispatch-public31-')as tmp:
  w=Path(tmp);root=w/'src';root.mkdir();installed(root,original)
  old_db=w/'old.db';old_report=publish(old,old_db,'index',root,artifacts/'original.scip');old_state=state(old_db)
  test('real old compiler declaration graph has no compiler-derived candidates',not facts(old_db)[1])
  warm=old_db if not stage else w/'stage.db'
  if stage:report=publish(new,warm,'index',root,artifacts/'original.scip')
  else:
   pinned=sqlite3.connect(warm.resolve().as_uri()+'?mode=ro',uri=True);pinned.execute('BEGIN');rev=pinned.execute('SELECT revision FROM repo').fetchone();old_virtual=pinned.execute('SELECT * FROM virtual_site').fetchall()
   report=publish(new,warm,'sync',root,artifacts/'original.scip')
   test('same-source epoch publication',report['published'] and report['revision']!=old_report['revision'])
   test('pinned old SQLite view remains old',pinned.execute('SELECT revision FROM repo').fetchone()==rev and pinned.execute('SELECT * FROM virtual_site').fetchall()==old_virtual);pinned.close()
  normal=exact(warm,'genuine original',expected)
  test('existing actual compiler ref records preserved',normal['ref']==old_state['ref'])
  test('same-input no-op',not publish(new,warm,'sync',root,artifacts/'original.scip')['published'])
  fresh=w/'fresh.db';publish(new,fresh,'index',root,artifacts/'original.scip');test('genuine warm/fresh exact',state(fresh)==normal)
  test('deliberately crossed relationship publishes exact new input',publish(new,warm,'sync',root,handoff/'crossed.scip')['published'])
  cross=exact(warm,'crossed relation',set());test('cross did not erase underlying accepted raw compiler relationship',len(cross['ref'])==len(normal['ref']) and cross['ref']!=normal['ref'])
  test('all compiler pins unchanged in crossed graph',cross['node']==normal['node'] or [r[:6]for r in cross['node']]==[r[:6]for r in normal['node']])
  fresh=w/'fresh-cross.db';publish(new,fresh,'index',root,handoff/'crossed.scip');test('crossed warm/fresh exact',state(fresh)==cross)
  publish(new,warm,'sync',root,artifacts/'original.scip');test('restore genuine exact',exact(warm,'restored',expected)==normal)
  installed(root,moved);err=command(new,warm,'sync',root,'--scip',artifacts/'original.scip',ok=False);test('stale original rejected atomically','changed source with unchanged SCIP document' in err and state(warm)==normal)
  test('moved actual recompiled source published',publish(new,warm,'sync',root,artifacts/'moved.scip')['published']);mv=exact(warm,'moved actual',expected)
  fresh=w/'fresh-moved.db';publish(new,fresh,'index',root,artifacts/'moved.scip');test('moved warm/fresh exact',state(fresh)==mv)
  test('moved no-op',not publish(new,warm,'sync',root,artifacts/'moved.scip')['published'])
  publish(new,warm,'sync',root,drop=True);removed=exact(warm,'explicit authority removal',set());test('compiler pins and refs retracted',all(r[5]is None for r in removed['node'])and all(r[-1]is None for r in removed['ref']))
  fresh=w/'fresh-source.db';publish(new,fresh,'index',root);test('authority removal warm/fresh exact',state(fresh)==removed)
  authored=json.loads(fixtures.read_bytes())
  shared_bindings={}
  if shared_handoff:
   # The two actual sibling-owner runs are already terminal on this exact
   # product. Rejoin receipts, never repeat them or call this a new runtime.
   expected_receipts={
    'qualified_literal_overloads':('annotated-handoff.json','75c16428cbca4e40f12be4c22460655141bb2a5042efe3b5efa1a8d5163b1c77',False),
    'unannotated_typed_overloads':('unannotated-handoff.json','f1e968b6c7b35e5581afcc89526ba93323afaa56fdedf6fe009709d51e27b7db',True),
   }
   for label,(name,expected_sha,has_compiler) in expected_receipts.items():
    p=shared_handoff/name;assert sha(p)==expected_sha;row=json.loads(p.read_bytes())
    case=next(z for z in authored if z['name']==label);produced=next(z for z in hand['cases'] if z['name']==label);want=sorted(case['candidates'])
    assert row['case']==label and row['cli_sha256']==hashes['new'] and row['graph_sdk_sha256']==hashes['graph']
    assert row['fixture_sha256']==FIXTURE and row['input_sha256']==produced['fixture_sha256']=={p:digest(s.encode())for p,s in case['files'].items()}
    assert row['compiler_artifact_sha256']==produced['artifact_sha256']==sha(handoff/(label+'.scip')) and row['producer_receipt_sha256']==HANDOFF
    assert row['driver_sha256']=='9f416b8f64fb349566438ae93f5365f3507a13da27083d4ae062e36b35a10f8d'
    assert row['before_ast']==row['after_explicit_removal_ast']==want and row['under_coverage_ast']==[] and row['under_coverage_compiler']==(want if has_compiler else [])
    assert row['covered_files']==sorted(p for p in case['files'] if p.endswith('.java'))
    assert row['before_sha256']==row['restored_sha256'] and all(row[x] is True for x in ('unauthorized_removal_refused','pinned_readers_unchanged','covered_warm_fresh_equal','restored_warm_fresh_equal','unchanged_no_op'))
    shared_bindings[label]={'receipt_sha256':expected_sha,'actual_compiler_candidates':row['under_coverage_compiler'],'scope':'Rejoined actual sibling-owner run, not executed again.'}
  else:
   for label,want in [('qualified_literal_overloads',set()),('unannotated_typed_overloads',typed)]:
    case=next(z for z in authored if z['name']==label);path=w/label;path.mkdir();data={p:s.encode()for p,s in case['files'].items()};installed(path,data);db=w/(label+'.db');art=handoff/(label+'.scip')
    publish(new,db,'index',path,art);got=exact(db,label,want);test(label+' actual compiler refs independently present',len([r for r in got['ref'] if r[1]=='overrides' and r[-1]])>=3)
    test(label+' no-op',not publish(new,db,'sync',path,art)['published']);publish(new,db,'sync',path,drop=True);after=exact(db,label+' removed',set());fresh=w/(label+'-fresh.db');publish(new,fresh,'index',path);test(label+' source-only authority removed warm/fresh',state(fresh)==after)
 test('all executable identities unchanged',hashes=={k:sha(p)for k,p in [('old',old),('new',new),('graph',graph),('scip',scip)]})
 receipt={'binaries_sha256':hashes,'baseline_sha256':BASELINE,'handoff_sha256':HANDOFF,'fixture_manifest_sha256':FIXTURE,'driver_sha256':sha(__file__),'stage':stage,'checks':checks,'observations':observations,'shared_handoff':shared_bindings,'scope':'Authentic compiler relationship navigation, no runtime or new original credit. Deliberately crossed artifact kept separate. Explicit authority removal permits independent AST recertification.'}
 out.write_text(json.dumps(receipt,indent=2)+'\n');print('actual compiler Java public checks',len(checks),flush=True)
if __name__=='__main__':
 p=argparse.ArgumentParser();[p.add_argument(k,type=Path)for k in ('up','old','new','graph','scip','artifacts','handoff','fixtures','out')];p.add_argument('--stage',action='store_true');p.add_argument('--shared-handoff',type=Path);check(**vars(p.parse_args()))
