#!/usr/bin/env python3
"""Strong source and negative controls for weak shape assertions in graph.test.ts. Not more whole bodies."""
import argparse,hashlib,importlib.util,json,os,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
def run(argv,cwd,env,inp=None):
 r=subprocess.run(list(map(str,argv)),cwd=cwd,env=env,input=inp,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=60)
 if r.returncode:raise RuntimeError('command failed: '+r.stderr[-1200:].decode())
 return r.stdout
def load():
 m=importlib.util.spec_from_file_location('graph_paired',HERE/'run.py');x=importlib.util.module_from_spec(m);m.loader.exec_module(x);return x
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('cli',type=Path);p.add_argument('probe',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
 x=load();up,cli,probe=(path.resolve()for path in (a.upstream,a.cli,a.probe));src=x.base.pinned_tests(up,x.base.PIN,['graph'])['graph'].decode();left="    const srcDir = path.join(testDir, 'src');";right="    // Initialize and index";assert src.count(left)==1 and src.count(right)==1;body=src[src.index(left):src.index(right)]
 with tempfile.TemporaryDirectory() as w:
  w=Path(w);project=w/'code';project.mkdir();home=w/'home';home.mkdir();env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home))
  writer=w/'writer.mjs';writer.write_text("import fs from 'node:fs';import path from 'node:path';const testDir=process.argv[2];\n"+body)
  run(['node',writer,project],w,env);db=w/'graph.db'
  def c(*args):return json.loads(run([cli,'--db',db,'--repo','r',*args,'--json'],w,env))
  index=c('index',project)
  def q(op,id=None,**args):
   if id is not None:args['id']=id
   out=json.loads(run([probe,op,db,'r'],w,env,json.dumps(args).encode()));assert out['revision']==index['revision'] and out['repo']=='r'
   return out['result']
  def sid(name,file=None):
   v=c('node',name,*(['--file',file] if file else []));assert not v['ambiguous'] and len(v['nodes'])==1,(name,v)
   return v['nodes'][0]['id']
  def checks(name,answer,expect): records.append({'control':name,'actual':answer,'expected':expect,'passed':answer==expect})
  records=[];proc,fmt,base,derived,printer=(sid(k)for k in ['processValue','formatValue','BaseClass','DerivedClass','Printable']);pt=sid('print','src/derived.ts')
  def names(nodes):return sorted({n['name']for n in nodes})
  path=q('path',proc,to=fmt);checks('shortest direct source call',[(t['node']['name'],t['edge']['kind'] if t['edge'] else None)for t in path],[('processValue',None),('formatValue','calls')])
  checks('reverse path does not exist',q('path',fmt,to=proc),None)
  checks('declared superclass, interface, actual subclass',names(q('hierarchy',derived)['nodes']),['BaseClass','DerivedClass','Printable'])
  checks('class has a proven descendant; do not include unrelated implementations by walking the base from here',names(q('hierarchy',base)['nodes']),['BaseClass','DerivedClass'])
  incoming=q('usages',fmt)['rows'];checks('actual caller in the published index',any(r['node']['name']=='processValue' and r['edge']['kind']=='calls' for r in incoming),True)
  an=q('ancestors',pt)['nodes'];checks('containment parent of concrete print method',any(n['id']==derived for n in an),True)
  # An exact edge-set check would be too strict: some extractors include implicit members.
  checks('named source members preserved in children',{'print','getName'}.issubset(names(q('children',derived)['nodes'])),True)
  ctx=q('context',derived);checks('context references are non-containment only',ctx['focal']['id']==derived and all(t['edge']['kind']!='contains' for t in ctx['outgoingRefs']+ctx['incomingRefs']),True)
  deps=q('dependencies',path='src/main.ts')['files'];checks('main depends on real utility / class files; not itself',{'src/derived.ts','src/utils.ts'}.issubset(deps) and 'src/main.ts' not in deps,True)
  checks('fixture has no dependency cycle',q('cycles')['cycles'],[])
  dead=names(q('unreferenced',kinds=['function'])['nodes']);checks('unreferenced local helper, not functions used or exported',('unusedHelper' in dead and not any(k in dead for k in ('formatValue','processValue','doubleValue'))),True)
  metrics=q('metrics',proc);checks('positive outgoing calls and no contained function',metrics['callCount']>0 and metrics['childCount']==0,True)
 result={'upstream':x.base.PIN,'suite_sha256':hashlib.sha256(src.encode()).hexdigest(),'fixture_writer_sha256':hashlib.sha256(body.encode()).hexdigest(),'cli_sha256':x.base.digest(cli),'probe_sha256':x.base.digest(probe),'script_sha256':x.base.digest(Path(__file__)),'scope':'Same pinned real source writer; independent stronger typed source checks, not 12 new unchanged original bodies. Exports, uses and reachability speak only for known indexed relationships.','controls':records}
 a.out.write_text(json.dumps(result,indent=2,ensure_ascii=False)+'\n');print(sum(t['passed']for t in records),'/',len(records))
 for t in records:
  if not t['passed']:print(t)
 if not all(t['passed']for t in records):raise SystemExit(1)
if __name__=='__main__':main()
