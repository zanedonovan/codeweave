"""Actual official nested Kotlin SCIP compiler on inert authored JVM inputs.
Only authenticated release bytes; no Gradle, fetched project scripts or Maven
plugin substitution. Raw artifacts and logs stay in private verification work.
"""
import hashlib,io,json,os,shutil,subprocess,sys,tempfile,zipfile
from pathlib import Path
H=Path(__file__).resolve().parent
ARCHIVE_SHA='a694cae143c32c5b6226362fb4bd268a8d13d3cd9b482819b3b0029a9a97b8fe'
SIGNED='a609ba1adaf630292df5a73ec4ba06c170caba93';TREE='f4deb2915571e5071df26a5482140883af2bffc7'
PLUGIN_SHA='326358ad964f54452a05b0db505fe40ad10b2b053f5ccfc8fc7e56aa80f4c239';COMPILER_SHA='b2f743ea5ba12f69e0f35e5d8d46069d74c8e2861087548a7e0e14a784bc4cf1'
SUPPORT=['kotlin-compiler-embeddable-2.2.0.jar','kotlin-stdlib-2.3.20.jar','kotlin-script-runtime-2.2.0.jar','kotlin-reflect-1.6.10.jar','kotlin-daemon-embeddable-2.2.0.jar','kotlinx-coroutines-core-jvm-1.8.0.jar','annotations-13.0.jar']
BINDINGS=['scip-java-bindings-0.9.0.jar','protobuf-java-4.34.2.jar']

def sha(p):
 with Path(p).open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def digest(b):return hashlib.sha256(b).hexdigest()
def git(g,*a):return subprocess.check_output(['git','-C',str(g),*a],text=True).strip()
def sdk(p,out):
 release=p/'scip-java-v0.13.1';assert sha(release)==ARCHIVE_SHA
 signed=json.loads((p/'official-commit.json').read_text());v=signed['commit']['verification'];assert signed['sha']==SIGNED and signed['commit']['tree']['sha']==TREE and v['verified'] is True and v['reason']=='valid';g=p/'official-source';assert git(g,'rev-parse','HEAD')==SIGNED and git(g,'rev-parse','HEAD^{tree}')==TREE
 assert 'kotlin = "2.2.0"'in git(g,'show',SIGNED+':gradle/libs.versions.toml')
 root=(out.parent if out.name=='corrected' else out)/'release-members';existing=root.exists();assert not root.is_symlink();root.mkdir(mode=0o700,exist_ok=True);members={};prefix='coursier/bootstrap/launcher/jars/'
 def save(name,b):
  q=root/name;assert q.parent==root and not q.is_symlink()
  if existing:assert q.is_file()and sha(q)==digest(b)and q.stat().st_size==len(b)
  else:assert not q.exists();q.write_bytes(b)
  assert sha(q)==digest(b);members[name]={'sha256':sha(q),'bytes':len(b)}
 with zipfile.ZipFile(release) as z:
  assert len(z.namelist())==len(set(z.namelist()))
  outer=z.read(prefix+'scip-java-0.13.1.jar');assert digest(outer)=='396a8a16b61e1ac1025be1443129de86625308f847bc8cbfacfa5d417ab7a584'
  with zipfile.ZipFile(io.BytesIO(outer))as j:
   assert len(j.namelist())==len(set(j.namelist()));plugin=j.read('scip-kotlinc.jar');assert digest(plugin)==PLUGIN_SHA
   with zipfile.ZipFile(io.BytesIO(plugin))as k:
    assert k.read('META-INF/services/org.jetbrains.kotlin.compiler.plugin.CompilerPluginRegistrar').decode().strip()=='org.scip_code.scip_java.kotlinc.AnalyzerRegistrar'
    assert k.read('META-INF/services/org.jetbrains.kotlin.compiler.plugin.CommandLineProcessor').decode().strip()=='org.scip_code.scip_java.kotlinc.AnalyzerCommandLineProcessor'
   save('scip-kotlinc.jar',plugin)
  for n in SUPPORT+BINDINGS:save(n,z.read(prefix+n))
  assert members[SUPPORT[0]]['sha256']==COMPILER_SHA
  assert sum(r['bytes']for r in members.values())<100_000_000 and {x.name for x in root.iterdir()}==members.keys()
 return release,root,members

def main():
 p,out=map(lambda x:Path(x).resolve(),sys.argv[1:]);assert p.name=='scip-javac30-sdk'and (out.name=='scip-kotlin31-sdk' or (out.name=='corrected'and out.parent.name=='scip-kotlin31-sdk'));base=out.parent if out.name=='corrected' else out;assert shutil.disk_usage(out).free>=500_000_000 and shutil.disk_usage('/tmp').free>=1_100_000_000
 release,root,members=sdk(p,out)
 java=Path('/usr/bin/java').resolve();assert java.is_file();javac=[java,'-m','jdk.compiler/com.sun.tools.javac.Main']
 receipt={'source_commit':SIGNED,'source_tree':TREE,'signed_verification_receipt_sha256':sha(p/'official-commit.json'),'release_sha256':sha(release),'compiler_abi':'2.2.0','official_shadow_plugin_sha256':PLUGIN_SHA,'authenticated_release_members':members,'jdk_java_sha256':sha(java),'jdk_javac_module':'jdk.compiler/com.sun.tools.javac.Main','rejected_initial_setup':{'exit':1,'log_sha256':sha(base/'producer-first.log'),'compiler_invoked':False,'reason':'Physical javac launcher absent; exact actual Java JDK compiler module used instead'},'fixture_sha256':{str(x.relative_to(H/'fixture')):sha(x)for x in sorted((H/'fixture').rglob('*.kt'))},'producer_sha256':sha(__file__),'decoder_source_sha256':sha(H/'Artifacts.java'),'actual_compiler_runs':[],'actual_compiler_cases':[],'scope':'Authenticated official embedded Kotlin JVM plugin, exact bundled compiler2.2.0 and named bundled runtime support (stdlib2.3.20 separately); direct inert authored fixture compilation only. No project execution; raw artifacts private.'}
 if out.name=='corrected':
  previous=json.loads((base/'compiler.json').read_text());assert previous['fixture_sha256']['ledger/Collision.kt']==sha(H/'fixture-compact-control/ledger/Collision.kt')and all(previous['fixture_sha256'][name]==d for name,d in receipt['fixture_sha256'].items()if name!='ledger/Collision.kt')
  receipt['previous_valid_compiler_but_legacy_parse_rejected']={'compiler_receipt_sha256':sha(base/'compiler.json'),'artifact_sha256':sha(base/'compiler.scip'),'legacy_setup_exit':1,'legacy_log_sha256':sha(base/'baseline-first.log'),'compact_fixture_sha256':sha(H/'fixture-compact-control/ledger/Collision.kt'),'actual_parse_probe_sha256':sha(base/'collision-parse-probe.json'),'scope':'Only compact class layout changed to a clean multi-line class body retaining same-row overload declarations; genuine compiler-valid compact case remains native parse rejected.'}
 def run(cmd,cwd,label):
  p=subprocess.run([str(x)for x in cmd],cwd=cwd,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=140,env={**os.environ,'LLVM_PROFILE_FILE':os.devnull});(out/(label+'.stdout')).write_bytes(p.stdout);(out/(label+'.stderr')).write_bytes(p.stderr)
  r={'label':label,'rc':p.returncode,'stdout_sha256':digest(p.stdout),'stderr_sha256':digest(p.stderr)};receipt['actual_compiler_runs'].append(r);(out/'compiler-progress.json').write_text(json.dumps(receipt,indent=2)+'\n');assert p.returncode==0,(label,p.returncode,p.stderr.decode(errors='replace')[-1500:]);return p.stdout+p.stderr
 compiler=os.pathsep.join(str(root/n)for n in SUPPORT);decoder_cp=os.pathsep.join(str(root/n)for n in BINDINGS)
 with tempfile.TemporaryDirectory(prefix='cw-kotlin31-auth-',dir='/tmp')as tmp:
  t=Path(tmp);src=t/'project';shutil.copytree(H/'fixture',src);decoder=t/'decoder';decoder.mkdir();classes=t/'classes';classes.mkdir();shards=t/'scip-shards';shards.mkdir()
  javac_version=run([*javac,'-version'],t,'javac-version').decode(errors='replace');assert javac_version.startswith('javac 21.');receipt['observed_javac_version']=javac_version.strip()
  version=run([java,'-cp',compiler,'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler','-version'],t,'compiler-version').decode(errors='replace');assert 'kotlinc-jvm 2.2.0'in version;receipt['observed_compiler_version']='kotlinc-jvm 2.2.0'
  run([*javac,'-proc:none','-encoding','UTF-8','-cp',decoder_cp,'-d',decoder,H/'Artifacts.java'],t,'decoder');full_cp=os.pathsep.join((str(decoder),decoder_cp))
  cp=os.pathsep.join(str(root/n)for n in (SUPPORT[1],SUPPORT[-1]));files=sorted(src.rglob('*.kt'));assert len(files)==5
  run([java,'-cp',compiler,'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler','-no-stdlib','-no-reflect','-jvm-target','17','-classpath',cp,'-Xplugin='+str(root/'scip-kotlinc.jar'),'-P','plugin:scip-kotlinc:sourceroot='+str(src),'-P','plugin:scip-kotlinc:targetroot='+str(shards),'-d',classes,*files],src,'compile')
  actual_shards=sorted(shards.rglob('*.scip'));assert len(actual_shards)==5 and all(x.stat().st_size>0 for x in actual_shards)
  receipt['actual_shard_sha256']={str(x.relative_to(shards)):sha(x)for x in actual_shards}
  artifact=out/'compiler.scip';assert not artifact.exists();run([java,'-jar',release,'aggregate','--no-parallel','--output',artifact,shards],src,'aggregate');assert artifact.is_file()and artifact.stat().st_size>0
  decoded=run([java,'-cp',full_cp,'Artifacts','inspect',artifact],t,'decoded').decode();docs=[x.split('\t')[1:]for x in decoded.splitlines()if x.startswith('DOC\t')];assert sorted(x[0]for x in docs)==sorted(receipt['fixture_sha256'])
  actual=run([java,'-m','jdk.jdeps/com.sun.tools.javap.Main','-cp',classes,'-p','-s','ledger.Wallet','ledger.Peer','ledger.Cart','ledger.CartKt','ledger.Collision','ledger.CrLf'],t,'javap').decode();assert 'public final int pay(int);'in actual and 'public final int pay(java.lang.String);'in actual
  # Deliberately separate current raw producer output and decoded position/role
  # counts; concrete trusted forms are selected only after these observations.
  receipt['actual_documents']=[dict(path=x[0],encoding=int(x[1]),occurrences=int(x[2]),text_utf16_units=int(x[3]))for x in docs];receipt['actual_compiler_cases']=[{'label':'genuine','compiled':True,'actual_documents':len(docs),'artifact_sha256':sha(artifact),'decoded_sha256':sha(out/'decoded.stdout')}]
  # Retain exact decoder class bytes and actual source fixture hashes for the
  # separately generated one-field counterfactual after decoded evidence.
  dst=out/'decoder-classes';shutil.copytree(decoder,dst);receipt['decoder_class_sha256']={str(x.relative_to(dst)):sha(x)for x in dst.rglob('*.class')}
 (out/'compiler.json').write_text(json.dumps(receipt,indent=2)+'\n');print('Actual official compiler/SCIP artifact',receipt['actual_documents'],sha(out/'compiler.json'),flush=True)
if __name__=='__main__':main()
