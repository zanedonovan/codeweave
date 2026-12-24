"""Actual official compiler relation -> old sealed CLI. No product changes or synthetic range trust."""
import argparse,hashlib,importlib.util,json,os,re,shutil,sqlite3,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
R=H.parents[1]
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
SUITE='__tests__/scip-derived-bridges.test.ts'
SUITE_SHA='dbb093b304f7ffed891bc38a395d75c242e09ecb5f8d21b032ff96f5ddec31a6'
PRODUCT='623ae8730a2dcb84f1ddbc54493f38e5df6bd28b'
OLD='91dbbdd37234f2e037fae4c7ce2e65e732ece18f30310ad2830beb0e29266c16'
GRAPH='46d5af20412eb50b662891bb49a8024735ff9bff1409e0d01d3ea223a01c3041'
SCIP='0e47a8f1a1e61840db1d719ac068a0758023965346931cdba72e01454883a012'
def sha(p):
 with open(p,'rb')as f:return hashlib.file_digest(f,'sha256').hexdigest()
def digest(s):return hashlib.sha256(s).hexdigest()
def fixture(up):
 raw=subprocess.check_output(['git','-C',up,'show',PIN+':'+SUITE])
 assert digest(raw)==SUITE_SHA
 out={}
 for symbol,path in [('STORE_JAVA','Store.java'),('DB_JAVA','DbStore.java')]:
  pattern=b'(?:^|\\n)const '+symbol.encode()+b' = `([^`]+)`;'
  rows=re.findall(pattern,raw)
  assert len(rows)==1 and b'${' not in rows[0] and b'\\'not in rows[0]
  out[path]=rows[0]
 assert out=={'Store.java':b'public interface Store {\n    void list();\n    void list(int page);\n}\n',
              'DbStore.java':b'public class DbStore implements Store {\n    public void list() { }\n    public void list(int page) { }\n}\n'}
 return out
def actual_records(text):
 docs={};defs=[];rels=[]
 for l in text.splitlines():
  fields=l.split('\t')
  if fields[0]=='DOC':
   assert len(fields)==5 and fields[1]not in docs
   docs[fields[1]]=dict(encoding=int(fields[2]),occurrences=int(fields[3]),text_length=int(fields[4]))
  elif fields[0]=='DEF':
   assert len(fields)==4
   defs.append(dict(path=fields[1],span=json.loads(fields[2]),symbol=fields[3]))
  elif fields[0]=='REL':
   assert len(fields)==6 and fields[4]in ('true','false')and fields[5]in ('true','false')
   rels.append(dict(path=fields[1],owner=fields[2],target=fields[3],is_implementation=fields[4]=='true',is_reference=fields[5]=='true'))
  else:raise ValueError(l)
 return docs,defs,rels
def identify(data,defs,rels,moved):
 anchors={}
 # Obtain actual token offsets from the exact authored/original source; not from
 # synthetic ranges in the upstream test and not from overload suffix guesses.
 for path,owner in [('Store.java','Store'),('DbStore.java','DbStore')]:
  lines=data[path].decode().splitlines();shift=int(moved and owner=='DbStore')
  for key,line,token in [(owner,shift,owner),
      (owner+':list()',1+shift,'list('),(owner+':list(int)',2+shift,'list(')]:
   col=lines[line].index(token);name=token.rstrip('(')
   found=[d for d in defs if d['path']==path and d['span']==[line,col,col+len(name)]]
   # An implicit constructor may share the type identifier span. It is not
   # the actual type descriptor and cannot stand in for the type definition.
   found=[d for d in found if d['symbol'].endswith('#' if key==owner else ').')]
   assert len(found)==1,(key,found,defs)
   anchors[key]=found[0]
 assert len({x['symbol']for x in anchors.values()})==6
 pairs=[('DbStore','Store'),('DbStore:list()','Store:list()'),('DbStore:list(int)','Store:list(int)')]
 for a,b in pairs:
  found=[r for r in rels if r['owner']==anchors[a]['symbol']and r['target']==anchors[b]['symbol']and r['is_implementation']]
  assert len(found)==1,(a,b,rels)
 for a in ('DbStore:list()','DbStore:list(int)'):
  related=[r for r in rels if r['owner']==anchors[a]['symbol']and r['is_implementation']and r['target']in (anchors['Store:list()']['symbol'],anchors['Store:list(int)']['symbol'])]
  assert len(related)==1,related
 return anchors,pairs
def run_baseline(up,sdk,old,graph,scip,out):
 for expected,p in [(OLD,old),(GRAPH,graph),(SCIP,scip)]:assert sha(p)==expected
 previous=R/'verification/scip_java30/produce.py'
 spec=importlib.util.spec_from_file_location('authenticated_java30',previous);auth=importlib.util.module_from_spec(spec);spec.loader.exec_module(auth)
 m,plugin,release=auth.validate(sdk)
 javac=Path(shutil.which('javac')or'').resolve();assert javac.is_file()
 env={**os.environ,'LLVM_PROFILE_FILE':os.devnull,'NO_COLOR':'1','GIT_CONFIG_NOSYSTEM':'1'}
 version=subprocess.check_output([javac,'-version'],stderr=subprocess.STDOUT,text=True,env=env).strip();assert version==m['compiler']
 cp=os.pathsep.join(map(str,[plugin,*[sdk/n for n in auth.DEPS]]));decode_cp=os.pathsep.join(str(sdk/n)for n in auth.DEPS if not n.startswith('scip-shared'))
 out.mkdir(exist_ok=False,parents=True);source=fixture(up);compiler_runs=[];rows=[]
 with tempfile.TemporaryDirectory(prefix='cw-java-dispatch31-')as tmp:
  w=Path(tmp);helper=w/'helper';helper.mkdir()
  def execute(cmd,cwd,label):
   z=subprocess.run(cmd,cwd=cwd,env=env,capture_output=True,timeout=90)
   compiler_runs.append(dict(label=label,rc=z.returncode,stdout_sha256=digest(z.stdout),stderr_sha256=digest(z.stderr)))
   # Keep exact local output for diagnosing a failed setup; omit absolute
   # local paths from committed receipt.
   (out/(label+'.log')).write_bytes(z.stdout+z.stderr)
   assert z.returncode==0,(label,z.returncode,z.stderr.decode(errors='replace')[-1000:])
   return z.stdout.decode()
  execute([javac,'-proc:none','-encoding','UTF-8','-cp',decode_cp,'-d',helper,H/'Relations.java'],w,'helper')
  helper_cp=os.pathsep.join([str(helper),decode_cp])
  for moved in (False,True):
   label='moved'if moved else'original';d=w/label;d.mkdir();root=d/'src';root.mkdir();classes=d/'classes';classes.mkdir();shards=d/'shards';shards.mkdir()
   data={p:(b'// moved declaration line\n'+s if moved and p=='DbStore.java'else s)for p,s in source.items()}
   for p,s in data.items():(root/p).write_bytes(s)
   witness=execute(['/usr/bin/java','-cp',helper_cp,'Relations','witness',root],d,label+'-elements')
   witness_rows=set(witness.splitlines());expected={'TYPE\tDbStore\tStore','METHOD\tStore\tlist():void','METHOD\tStore\tlist(int):void','METHOD\tDbStore\tlist():void','METHOD\tDbStore\tlist(int):void','OVERRIDE\tlist():void\tlist():void','OVERRIDE\tlist(int):void\tlist(int):void'}
   assert witness_rows==expected,(label,witness_rows)
   execute([javac,'-proc:none','-encoding','UTF-8','-processorpath',cp,f'-Xplugin:scip -sourceroot:{root} -targetroot:{shards}','-d',classes,*sorted(root.glob('*.java'))],root,label+'-compile')
   cf=list(shards.rglob('*.scip'));assert len(cf)==2 and all(p.stat().st_size>0 for p in cf)
   artifact=out/(label+'.scip');execute(['/usr/bin/java','-jar',release,'aggregate','--no-parallel','--output',artifact,shards],root,label+'-aggregate')
   official=execute(['/usr/bin/java','-cp',helper_cp,'Relations','inspect',artifact],d,label+'-decoded')
   docs,defs,rels=actual_records(official);assert set(docs)==set(data)
   anchors,pairs=identify(data,defs,rels,moved)
   native_inspect=json.loads(subprocess.check_output([scip],input=json.dumps({'operation':'documents','paths':[str(artifact)]}).encode(),env=env,cwd=d,timeout=60))
   native_rel={(x['relativePath'],s['symbol'],r['symbol'])for x in native_inspect for s in x['symbols']for r in s['relationships']if r['isImplementation']}
   for a,b in pairs:
    assert (anchors[a]['path'],anchors[a]['symbol'],anchors[b]['symbol'])in native_rel
   db=d/'graph.db'
   def query(*args):
    z=subprocess.run([old,'--db',db,'--repo','r','--json',*args],cwd=d,env=env,capture_output=True,text=True,timeout=60)
    assert z.returncode==0,(args,z.stderr[-1000:])
    return json.loads(z.stdout)
   indexed=query('index',root,'--scip',artifact)
   with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)as cx:
    records=cx.execute('SELECT id,path,name,kind,start_line,scip FROM node WHERE repo=?',('r',)).fetchall()
    raw=cx.execute('SELECT src,dst,kind,line,col,provenance FROM edge WHERE repo=?',('r',)).fetchall()
    refs=cx.execute('SELECT src,kind,line,col,scip FROM ref WHERE repo=?',('r',)).fetchall()
   actual_graph=json.loads(subprocess.check_output([scip],input=json.dumps({'operation':'graph','archive':str(db),'repo':'r'}).encode(),env=env,cwd=d,timeout=60))
   ids={}
   for k,v in anchors.items():
    hits=[r for r in records if r[-1]==v['symbol']and r[1]==v['path']and r[4]==v['span'][0]+1]
    assert len(hits)==1,(k,hits,records)
    ids[k]=hits[0][0]
   assert len(set(ids.values()))==6
   relationships=[]
   # Covered compiler facts are retained as exact-symbol refs, not fabricated
   # materialized heuristic edge rows. Require both the source-bound stored
   # ref and its real public LocalGraph SCIP projection.
   for a,b in pairs:
    kind='implements'if a=='DbStore'else'overrides'
    owned=[r for r in refs if r[0]==ids[a]and r[1]==kind and r[-1]==anchors[b]['symbol']]
    projected=[e for e in actual_graph['edges']if e['source']==ids[a]and e['target']==ids[b]and e['kind']==kind and e['provenance']=='scip']
    assert len(owned)==len(projected)==1 and (owned[0][2],owned[0][3])==(projected[0]['line'],projected[0]['column']),(a,b,kind,owned,projected)
    relationships.append(dict(implementation=a,contract=b,kind=kind,line=owned[0][2],column=owned[0][3],provenance=projected[0]['provenance'],target_full_symbol=owned[0][-1]))
   reciprocal=[]
   for a,b in pairs[1:]:
    actual=[e for e in actual_graph['edges']if e['source']==ids[b]and e['target']==ids[a]and e['kind']=='overrides'and e['provenance']=='scip']
    actual_rel=[r for r in rels if r['owner']==anchors[b]['symbol']and r['target']==anchors[a]['symbol']and r['is_implementation']]
    assert len(actual)==len(actual_rel)==1,(a,b,actual,actual_rel)
    reciprocal.append(dict(contract=b,implementation=a,kind='overrides',provenance='scip',line=actual[0]['line'],column=actual[0]['column']))
   candidates=[]
   for a,b in pairs[1:]:
    actual=[r for r in raw if r[:3]==(ids[b],ids[a],'calls')]
    forwards=query('callees',ids[b]);reverse=query('callers',ids[a]);impact=query('impact',ids[a],'--depth','1')
    sdk_graph=json.loads(subprocess.check_output([graph,'callGraph',db,'r'],input=json.dumps({'id':ids[b],'depth':1}).encode(),env=env,cwd=d,timeout=60))
    matches=lambda g:[e for e in g['edges']if e['kind']=='calls'and e['from']['id']==ids[b]and e['to']['id']==ids[a]]
    sd=[e for e in sdk_graph['result']['edges']if e['kind']=='calls'and e['source']==ids[b]and e['target']==ids[a]]
    assert bool(actual)==bool(matches(forwards))==bool(matches(reverse))==bool(matches(impact))==bool(sd),(a,b,actual,forwards,reverse,impact,sd)
    candidates.append(dict(contract=b,implementation=a,old_public_candidate=bool(actual),raw_rows=actual))
   rows.append(dict(case=label,source_sha256={p:digest(s)for p,s in data.items()},artifact_sha256=sha(artifact),actual_compiler_elements=sorted(witness_rows),source_anchors=anchors,compiler_docs=docs,official_relationships=rels,accepted_compiler_graph_relationships=relationships,actual_reciprocal_method_relationships=reciprocal,old_candidates=candidates,revision=indexed['revision'],actual_compiler_shards=2))
   print(label,'actual javac exact two overrides',[(r['contract'],r['implementation'],r['old_public_candidate'])for r in candidates],flush=True)
 confirmed=all(len(r['old_candidates'])==2 and all(not x['old_public_candidate']for x in r['old_candidates'])for r in rows)
 result=dict(product=PRODUCT,upstream=PIN,suite=SUITE,suite_sha256=SUITE_SHA,original_sites=[126,134,143],static_expect_sites=5,new_original_credit=0,compiler_source_commit=auth.SOURCE_COMMIT,compiler_source_tree=auth.SOURCE_TREE,official_release_sha256=auth.RELEASE,verified_sdk_source_build_receipt_sha256=sha(sdk/'source-build.json'),source_built_plugin_sha256=auth.BUILT,authenticated_deps=auth.DEPS,compiler=version,compiler_executable_sha256=sha(javac),jdk_launcher_sha256=sha(Path('/usr/bin/java').resolve()),previous_auth_driver_sha256=sha(previous),driver_sha256=sha(__file__),java_witness_sha256=sha(H/'Relations.java'),old_cli_sha256=sha(old),old_graph_probe_sha256=sha(graph),old_scip_probe_sha256=sha(scip),compiler_runs=compiler_runs,cases=rows,genuine_old_missing_two_confirmed=confirmed)
 (out/'baseline.json').write_text(json.dumps(result,indent=2)+'\n')
 print('Genuine old missing two:',confirmed,flush=True)
 assert confirmed,'stop: old exact navigation defect absent or incomplete'
if __name__=='__main__':
 p=argparse.ArgumentParser()
 for a in ('upstream','sdk','old','graph','scip','output'):p.add_argument(a,type=Path)
 a=p.parse_args();run_baseline(*(getattr(a,k).resolve()for k in ('upstream','sdk','old','graph','scip','output')))
