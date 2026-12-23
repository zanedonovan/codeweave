"""Fixed 17 historical whole-body invocations via existing native adapters."""
import hashlib,importlib.util,json,os,re,shlex,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
S=importlib.util.spec_from_file_location('extract_lane',H.parent/'extraction_bodies/run_extraction.py');X=importlib.util.module_from_spec(S);S.loader.exec_module(X)
sets=[
 ('native_dialects',['Kotlin Multiplatform expect/actual','Static-member / value-read references','Cross-language type/import gate (RN name collisions)','Same-directory include + KMP import resolution'],[5193,5272,5738,5781,5819,5861,6196,6224]),
 ('import_bindings',['Python import dependency linking (blast-radius recall)','Go cross-package composite literals (blast-radius recall)'],[8747,8764,8782,8802,8828,8845,8865,8893,8911])
]
def measure(up,cli,source,query,prior):
 pin=X.pinned_tests(up,X.PIN,['extraction']);selector=H.parent/'extended_bodies/select.cjs';rows=[]
 modules={'source-core.mjs':X.HERE/'adapter.mjs','c-rules.mjs':H.parent/'c_family_rules/adapter.mjs','graph-query.mjs':H.parent/'graph_bodies/adapter.mjs','old-graph.mjs':H.parent/'extended_bodies/graph-adapter.mjs','cli-core.mjs':H.parent/'portable_bodies/adapter.mjs'}
 for adapter,groups,lines in sets:
  cases=json.loads(subprocess.check_output(['node',selector,up],input=json.dumps({'extraction.test.ts':{'source':pin['extraction'].decode(),'groups':groups}}).encode()))
  assert [r['line']for r in cases]==lines
  opts=dict(adapter_path=H.parent/adapter/'adapter.mjs',support_modules=modules,expected_count=len(lines),pattern='^(?:'+'|'.join(map(re.escape,groups))+') ',require_assertions=True,alias_names=X.ALIASES)
  with tempfile.TemporaryDirectory()as d:
   w=Path(d);transport=w/'native-launch';transport.write_text('#!/bin/sh\nif [ "$#" -eq 0 ]; then exec '+shlex.quote(str(source))+'; fi\nexec '+shlex.quote(str(cli))+' "$@"\n');transport.chmod(0o700)
   saved=os.environ.get('CODEWEAVE_GRAPH_PROBE');os.environ['CODEWEAVE_GRAPH_PROBE']=str(query)
   try:a=X.lane(w,up,transport,False,pin,**opts);b=X.lane(w,up,transport,True,pin,**opts)
   finally:
    if saved is None:os.environ.pop('CODEWEAVE_GRAPH_PROBE',None)
    else:os.environ['CODEWEAVE_GRAPH_PROBE']=saved
  for r in cases:
   k=r['file'],r['title'];assert a[k]['status']=='passed'
   assert b[k]['status']=='passed'or b[k].get('failure','').startswith(('AssertionError:','Error: NativeExtractionError:','NativeExtractionError:')),(k,b[k])
   rows.append(dict(**r,reference=a[k],rust=b[k]))
 assert len(rows)==17 and sum(r['expect_sites']for r in rows)==43
 old={}
 for name in ['p16-native','p15-imports']:
  for r in json.loads((prior/(name+'.json')).read_text())['cases']:old[(r['file'],r['line'],r['title'],r['expect_sites'])]=r['rust']['status']
 gains=[];losses=[];count=0
 for r in rows:
  k=tuple(r[t]for t in ('file','line','title','expect_sites'));previous=old[k];count+=previous=='passed';now=r['rust']['status']
  if previous!=now:(gains if now=='passed' else losses).append(r['line'])
 assert count==10 and not losses,(count,losses)
 assert set(gains)<= {5193,5738,6224,8911},gains
 return dict(upstream=X.PIN,source_sha256=hashlib.sha256(pin['extraction']).hexdigest(),native_pass=sum(r['rust']['status']=='passed'for r in rows),reference_pass=17,prior_pass=count,gains=gains,losses=losses,new_declaration_sites=0,probe_sha256={'cli':X.digest(cli),'source':X.digest(source),'graph':X.digest(query)},prior_sha256={f:X.digest(prior/f)for f in ('p16-native.json','p15-imports.json')},harness_sha256={str(x.relative_to(H.parents[1])):X.digest(x)for x in [Path(__file__),selector,Path(X.__file__),H.parent/'portable_bodies/run.py',*modules.values(),*[H.parent/a/'adapter.mjs' for a,_,_ in sets]]},cases=rows)
if __name__=='__main__':
 up,cli,source,query,prior,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(up,cli,source,query,prior);out.write_text(json.dumps(m,indent=2)+'\n');print({k:m[k]for k in ('prior_pass','native_pass','gains','losses')})
