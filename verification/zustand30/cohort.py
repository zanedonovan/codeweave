"""One exact replay of 15 previously linked, unchanged original declarations (no new credit)."""
import importlib.util,json,os,re,shlex,subprocess,sys,tempfile
from pathlib import Path
from baseline import sha,PIN
H=Path(__file__).resolve().parent
V=H.parent; R=V.parent
def load(path,name):
 sp=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(sp);sp.loader.exec_module(m);return m
O=load(V/'member_ownership/run.py','ownership30'); F=load(V/'rtk_java_local/run.py','framework30')
OLD=V/'quality/e2cf557'
FILES={'object-literal-methods':[40,75,94,110,120,140],
       'vue-store-extraction':[34,122],'vuex-dispatch-synthesizer':[36],
       'pinia-store-synthesizer':[32,95],'redux-thunk-synthesizer':[33,91],
       'rtk-query-synthesizer':[37,168]}
def measure(up,cli,source,query):
 want={(k+'.test.ts',l)for k,vs in FILES.items()for l in vs}
 old={}
 for fn in ('p18-ownership.json','p26-framework.json'):
  d=json.loads((OLD/fn).read_text());assert d['upstream']==PIN
  for r in d['cases']:
   k=(r['file'],r['line'])
   if k in want:assert k not in old;old[k]=r
 assert old.keys()==want and len(want)==15 and sum(r['expect_sites']for r in old.values())==53
 bodies=F.p.pinned_tests(up,PIN,list(FILES));actual=[];harness={Path(__file__).resolve(),V/'member_ownership/run.py',V/'rtk_java_local/run.py',Path(O.X.__file__),F.P,F.Q}
 for names in [list(FILES)[:1],list(FILES)[1:]]:
  pin={k:bodies[k]for k in names};selected=[]
  for file in names:
   selected+=json.loads(subprocess.check_output(['node',F.Q,up],input=json.dumps(dict(file=file+'.test.ts',lines=FILES[file],source=pin[file].decode())).encode()))
  for r in selected:
   k=(r['file'],r['line']); prior=old[k]
   assert r['title']==prior['title']and r['expect_sites']==prior['expect_sites'],(r,prior)
  opts=dict(pattern='^(?:'+'|'.join(re.escape(r['title'])for r in selected)+')$',expected_count=len(selected),require_assertions=True)
  with tempfile.TemporaryDirectory(prefix='zustand30-literal-')as tmp:
   w=Path(tmp)
   if len(names)==1:
    modules={'dialects.mjs':V/'native_dialects/adapter.mjs','source-core.mjs':O.X.HERE/'adapter.mjs','c-rules.mjs':V/'c_family_rules/adapter.mjs','graph-query.mjs':V/'graph_bodies/adapter.mjs','old-graph.mjs':V/'extended_bodies/graph-adapter.mjs','cli-core.mjs':V/'portable_bodies/adapter.mjs'}
    opts.update(adapter_path=V/'member_ownership/adapter.mjs',support_modules=modules,alias_names=tuple(dict.fromkeys((*O.X.ALIASES[:-1],'../src/index','../src'))))
    transport=w/'launch';transport.write_text('#!/bin/sh\nif [ "$#" -eq 0 ]; then exec '+shlex.quote(str(source))+'; fi\nexec '+shlex.quote(str(cli))+' "$@"\n');transport.chmod(0o700);os.environ['CODEWEAVE_GRAPH_PROBE']=str(query)
    a=O.X.lane(w,up,transport,False,pin,**opts);b=O.X.lane(w,up,transport,True,pin,**opts)
   else:
    modules={'cli-core.mjs':V/'portable_bodies/adapter.mjs','cli-graph.mjs':V/'extended_bodies/graph-adapter.mjs'}
    opts.update(adapter_path=V/'framework22/adapter.mjs',support_modules=modules,alias_names=('../src','../src/resolution/frameworks/express','../src/extraction/tree-sitter-helpers'))
    a=F.p.lane(w,up,cli,False,pin,**opts);b=F.native(w,up,cli,pin,opts)
   harness.update([opts['adapter_path'],*modules.values()])
  assert a.keys()==b.keys()=={(r['file'],r['title'])for r in selected}
  for r in selected:
   k=(r['file'],r['title']); prior=old[(r['file'],r['line'])]
   assert a[k]['status']=='passed'
   assert b[k]['status']=='passed' or (b[k].get('failure')or'').startswith(('AssertionError:','TypeError: Cannot read properties of undefined')),(r,b[k])
   actual.append(dict(**r,reference=a[k],rust=b[k],previous=prior['rust']['status']))
 assert len(actual)==15
 previous=sum(r['previous']=='passed'for r in actual);current=sum(r['rust']['status']=='passed'for r in actual)
 gains=[(r['file'],r['line'])for r in actual if r['previous']!='passed'and r['rust']['status']=='passed']
 losses=[(r['file'],r['line'])for r in actual if r['previous']=='passed'and r['rust']['status']!='passed']
 assert previous==13 and current==14 and gains==[('object-literal-methods.test.ts',140)] and not losses,(previous,current,gains,losses)
 return dict(upstream=PIN,source_sha256={k+'.test.ts':sha_content(v)for k,v in bodies.items()},cli_sha256=sha(cli),source_probe_sha256=sha(source),graph_probe_sha256=sha(query),baseline_receipts={f:sha(OLD/f)for f in ('p18-ownership.json','p26-framework.json')},harness_sha256={str(x.relative_to(R)):sha(x)for x in sorted(harness)},reference_pass=15,previous_native=previous,native_pass=current,gains=gains,losses=losses,expect_sites=53,new_credit=0,cases=actual)
def sha_content(s):
 import hashlib
 return hashlib.sha256(s).hexdigest()
if __name__=='__main__':
 up,cli,source,query,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(up,cli,source,query);out.write_text(json.dumps(m,indent=2)+'\n');print({k:m[k]for k in ('reference_pass','previous_native','native_pass','gains','losses','new_credit')},flush=True)
