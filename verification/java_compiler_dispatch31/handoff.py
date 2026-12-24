"""One official-producer run shared with AST-only Java owner. Inert source only."""
import argparse, hashlib, importlib.util, json, os, shutil, subprocess, tempfile
from pathlib import Path
from baseline import H,R,actual_records,digest,sha
FIXTURE='1bbe3c2789b8a5fccc836b8ae9522c73c8b41ba78c255923a2fa5d632ede2c16'
JARS={'spring-context-6.2.8.jar':'1cf85780301b86f8d876a2dfbfbdd9ee187179cdb361337a2ba4ee56025f6432','spring-core-6.2.8.jar':'27f640340164d74a0e90ee176b75d5a18a93f82fa96f444a757acf0bf3ae7257'}

def run(fixture,sdk,spring,old_artifact,out):
 assert sha(fixture)==FIXTURE
 for jar,h in JARS.items():assert sha(spring/jar)==h
 spec=importlib.util.spec_from_file_location('auth',R/'verification/scip_java30/produce.py');auth=importlib.util.module_from_spec(spec);spec.loader.exec_module(auth)
 m,plugin,release=auth.validate(sdk)
 javac=Path(shutil.which('javac')or'').resolve();assert javac.is_file()
 env={**os.environ,'LLVM_PROFILE_FILE':os.devnull,'GIT_CONFIG_NOSYSTEM':'1'}
 version=subprocess.check_output([javac,'-version'],stderr=subprocess.STDOUT,text=True,env=env).strip();assert version==m['compiler']
 cp=os.pathsep.join(map(str,[plugin,*[sdk/n for n in auth.DEPS]]));decode_cp=os.pathsep.join(str(sdk/n)for n in auth.DEPS if not n.startswith('scip-shared'))
 classpath=os.pathsep.join(str(spring/n)for n in JARS)
 out.mkdir(exist_ok=False,parents=True);rows=[];runs=[]
 choices=json.loads(fixture.read_bytes());choices=[next(row for row in choices if row['name']==name)for name in ('qualified_literal_overloads','unannotated_typed_overloads')]
 with tempfile.TemporaryDirectory(prefix='cw-java-handoff31-')as tmp:
  w=Path(tmp);helper=w/'helper';helper.mkdir()
  def execute(cmd,cwd,label):
   z=subprocess.run(cmd,cwd=cwd,env=env,capture_output=True,timeout=90)
   (out/(label+'.log')).write_bytes(z.stdout+z.stderr);runs.append(dict(label=label,rc=z.returncode,stdout_sha256=digest(z.stdout),stderr_sha256=digest(z.stderr)))
   assert z.returncode==0,(label,z.returncode,z.stderr.decode(errors='replace')[-1000:]);return z.stdout.decode()
  execute([javac,'-proc:none','-encoding','UTF-8','-cp',decode_cp,'-d',helper,H/'Relations.java',H/'Handoff.java'],w,'helper')
  helper_cp=os.pathsep.join([str(helper),decode_cp])
  assert sha(old_artifact)=='5e8aa681a834d0c6173c0ac54031d2adc1c6c4874a2f71b783b07d47c19d40a9'
  crossed=out/'crossed.scip';start='scip-java maven . . '
  witness=execute(['/usr/bin/java','-cp',helper_cp,'Handoff','cross',old_artifact,crossed,start+'DbStore#list().',start+'Store#list().',start+'Store#list(+1).'],w,'actual-artifact-cross')
  assert witness.strip().split('\t')==['CROSS',start+'DbStore#list().',start+'Store#list().',start+'Store#list(+1).','1']
  for case in choices:
   name=case['name'];fixture_files=case['files'];d=w/name;d.mkdir();root=d/'src';root.mkdir();classes=d/'classes';classes.mkdir();shards=d/'shards';shards.mkdir()
   for p,s in fixture_files.items():
    target=root/p;target.parent.mkdir(parents=True,exist_ok=True);target.write_bytes(s.encode())
   witness=execute(['/usr/bin/java','-cp',helper_cp,'Handoff','witness',root,classpath],d,name+'-elements')
   expected={'TYPE\timpl.Driver\tapi.Port','OVERRIDE\tread(int,api.Data):api.Data\tread(int,api.Data):api.Data','OVERRIDE\tread(api.Data,int):int\tread(api.Data,int):int','OVERRIDE\tstop():void\tstop():void'}
   assert set(witness.splitlines())==expected,(name,witness)
   execute([javac,'-proc:none','-encoding','UTF-8','-cp',classpath,'-processorpath',cp,f'-Xplugin:scip -sourceroot:{root} -targetroot:{shards}','-d',classes,*sorted(root.rglob('*.java'))],root,name+'-compile')
   cf=list(shards.rglob('*.scip'));assert len(cf)==3 and all(p.stat().st_size>0 for p in cf)
   artifact=out/(name+'.scip');execute(['/usr/bin/java','-jar',release,'aggregate','--no-parallel','--output',artifact,shards],root,name+'-aggregate')
   decoded=execute(['/usr/bin/java','-cp',helper_cp,'Relations','inspect',artifact],d,name+'-decoded');docs,defs,rels=actual_records(decoded)
   assert set(docs)=={p for p in fixture_files if p.endswith('.java')}
   for a,b in [('impl/Driver#','api/Port#'),('impl/Driver#read().','api/Port#read().'),('impl/Driver#read(+1).','api/Port#read(+1).'),('impl/Driver#stop().','api/Port#stop().')]:
    hits=[r for r in rels if r['owner']==start+a and r['target']==start+b and r['is_implementation']];assert len(hits)==1,(a,b,rels)
   rows.append(dict(name=name,fixture_sha256={p:digest(s.encode())for p,s in fixture_files.items()},compiler_elements=sorted(expected),docs=docs,definitions=defs,relationships=rels,artifact_sha256=sha(artifact),actual_compiler_shards=3))
 receipt=dict(compiler=version,compiler_executable_sha256=sha(javac),jdk_launcher_sha256=sha(Path('/usr/bin/java').resolve()),official_producer_sha256=sha(plugin),official_release_sha256=sha(release),producer_source_build_receipt_sha256=sha(sdk/'source-build.json'),spring_sha256=JARS,source_fixture_manifest_sha256=FIXTURE,actual_compiler_runs=runs,cases=rows,counterfactual=dict(original_sha256=sha(old_artifact),altered_sha256=sha(crossed),decoded_fields_changed=1,authentic_producer_artifact=False),driver_sha256=sha(__file__),witness_source_sha256=sha(H/'Handoff.java'),decoder_source_sha256=sha(H/'Relations.java'),scope='Exact authored Java fixture and compiler relationships, not execution/runtime proof. Crossed original artifact is a labeled deliberate single-field counterfactual.')
 (out/'handoff.json').write_text(json.dumps(receipt,indent=2)+'\n');print('actual official producer handoff',len(rows),'cases, crossed field 1',flush=True)
if __name__=='__main__':
 p=argparse.ArgumentParser();[p.add_argument(k,type=Path)for k in ('fixture','sdk','spring','old_artifact','out')];a=p.parse_args();run(**vars(a))
