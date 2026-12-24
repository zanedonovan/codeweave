"""Actual separate moved-source and default/dotted package owner forms.
Reuses exactly the already authenticated official producer/JDK/decoder.
Never reruns the successful original genuine compile."""
import hashlib,json,os,shutil,subprocess,sys,tempfile
from pathlib import Path
from produce import H,ARCHIVE_SHA,COMPILER_SHA,PLUGIN_SHA,SUPPORT,BINDINGS,sha,digest

def main():
 sdk,b=map(lambda x:Path(x).resolve(),sys.argv[1:]);assert b.name=='corrected'and b.parent.name=='scip-kotlin31-sdk';base=b.parent;root=base/'release-members';release=sdk/'scip-java-v0.13.1';r=json.loads((b/'compiler.json').read_text());obs=json.loads((b/'baseline.json').read_text())
 assert sha(release)==ARCHIVE_SHA and r['release_sha256']==ARCHIVE_SHA and r['compiler_abi']=='2.2.0'and r['official_shadow_plugin_sha256']==PLUGIN_SHA and r['producer_sha256']==sha(H/'produce.py')and r['decoder_source_sha256']==sha(H/'Artifacts.java')
 assert obs['actual_legacy_defect_reproduced']is True and obs['compiler_receipt_sha256']==sha(b/'compiler.json')
 for name,entry in r['authenticated_release_members'].items():assert sha(root/name)==entry['sha256']
 assert sha(root/SUPPORT[0])==COMPILER_SHA
 for name,h in r['fixture_sha256'].items():assert sha(H/'fixture'/name)==h
 for name,h in r['decoder_class_sha256'].items():assert sha(b/'decoder-classes'/name)==h
 java=Path('/usr/bin/java').resolve();assert sha(java)==r['jdk_java_sha256'];compiler=os.pathsep.join(str(root/n)for n in SUPPORT);decoder_cp=os.pathsep.join([str(b/'decoder-classes'),*(str(root/n)for n in BINDINGS)]);target_cp=os.pathsep.join(str(root/n)for n in (SUPPORT[1],SUPPORT[-1]))
 result={'previous_actual_compiler_receipt_sha256':sha(b/'compiler.json'),'actual_old_baseline_sha256':sha(b/'baseline.json'),'driver_sha256':sha(__file__),'actual_compiler_runs':[],'actual_cases':[],'scope':'Separate actual moved existing sources and explicit default/dotted-package ordinary source controls; exact same SDK/compiler, no increased native original denominator.'}
 def run(cmd,cwd,label):
  p=subprocess.run([str(x)for x in cmd],cwd=cwd,capture_output=True,timeout=140,env={**os.environ,'LLVM_PROFILE_FILE':os.devnull});(b/(label+'.stdout')).write_bytes(p.stdout);(b/(label+'.stderr')).write_bytes(p.stderr);result['actual_compiler_runs'].append(dict(label=label,rc=p.returncode,stdout_sha256=digest(p.stdout),stderr_sha256=digest(p.stderr)));(b/'followup-progress.json').write_text(json.dumps(result,indent=2)+'\n');assert p.returncode==0,(label,p.stderr.decode(errors='replace')[-1000:]);return p.stdout
 for label,source in [('moved',H/'fixture'),('owner-forms',H/'fixture-owner-forms')]:
  with tempfile.TemporaryDirectory(prefix='cw-kotlin31-follow-',dir='/tmp')as t:
   t=Path(t);src=t/'project';shutil.copytree(source,src);classes=t/'classes';classes.mkdir();shards=t/'shards';shards.mkdir()
   if label=='moved':
    p=src/'ledger/Wallet.kt';original=p.read_bytes();assert original.startswith(b'package ledger\n\n');p.write_bytes(original.replace(b'package ledger\n\n',b'package ledger\n\n\n',1));assert p.read_bytes().replace(b'package ledger\n\n\n',b'package ledger\n\n',1)==original
   files=sorted(src.rglob('*.kt'));assert len(files)==(5 if label=='moved'else 2)
   run([java,'-cp',compiler,'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler','-no-stdlib','-no-reflect','-jvm-target','17','-classpath',target_cp,'-Xplugin='+str(root/'scip-kotlinc.jar'),'-P','plugin:scip-kotlinc:sourceroot='+str(src),'-P','plugin:scip-kotlinc:targetroot='+str(shards),'-d',classes,*files],src,label+'-compile')
   actual=sorted(shards.rglob('*.scip'));assert len(actual)==len(files)
   artifact=b/(label+'.scip');assert not artifact.exists();run([java,'-jar',release,'aggregate','--no-parallel','--output',artifact,shards],src,label+'-aggregate')
   decoded=run([java,'-cp',decoder_cp,'Artifacts','inspect',artifact],t,label+'-decoded').decode();docs=[x.split('\t')[1:]for x in decoded.splitlines()if x.startswith('DOC\t')];assert len(docs)==len(files)and all(x[1]=='0'for x in docs)
   shapes=('scip-java maven . . Plain#','scip-java maven . . Plain#get().','scip-java maven . . topPlain().','scip-java maven . . ledger/nested/Extra#','scip-java maven . . ledger/nested/Extra#get().','scip-java maven . . ledger/nested/topExtra().')
   if label=='owner-forms':
    definitions={x.split('\t')[-1]for x in decoded.splitlines()if x.startswith('OCC\t')and x.split('\t')[3]=='1'};assert set(shapes)<=definitions
   result['actual_cases'].append(dict(label=label,fixture_sha256={str(x.relative_to(src)):sha(x)for x in files},artifact_sha256=sha(artifact),decoded_sha256=sha(b/(label+'-decoded.stdout')),shard_sha256={str(x.relative_to(shards)):sha(x)for x in actual},docs=[dict(path=x[0],encoding=int(x[1]),occurrences=int(x[2]))for x in docs],ordinary_owner_forms=list(shapes)if label=='owner-forms'else []))
 (b/'producer-followup.json').write_text(json.dumps(result,indent=2)+'\n');print('Actual separate compiler moved and default/dotted owner control',sha(b/'producer-followup.json'),flush=True)
if __name__=='__main__':main()
