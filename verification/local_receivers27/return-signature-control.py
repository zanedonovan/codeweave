"""Actual compiler witness for the already-present mismatched return-type native control."""
import hashlib,json,os,subprocess,sys,tempfile
from pathlib import Path
from runtime import PIN,sha
H=Path(__file__).resolve().parent
def measure(up,dart):
 source=subprocess.check_output(['git','-C',up,'show',PIN+':__tests__/resolution.test.ts'])
 assert hashlib.sha256(source).hexdigest()=='ed1ba17aa8a0cf147176d820688ee300528272cd55a160c23a030c818884ec99'
 literal=json.loads(subprocess.check_output(['node',H/'fixtures.cjs',up],input=source))['Dart (var x = T())']['src']
 actual=literal.replace("int log() { return 1; }","String log() { return 'a'; }")
 assert actual!=literal
 with tempfile.TemporaryDirectory()as d:
  w=Path(d);home=w/'home';home.mkdir()
  (w/'svc.dart').write_text(actual);(w/'driver.dart').write_text("import 'svc.dart';\nvoid main() { print(use()); }\n")
  env={**os.environ,'HOME':str(home),'PUB_CACHE':str(home/'pub'),'XDG_CONFIG_HOME':str(home/'config'),'CI':'1','DART_SUPPRESS_ANALYTICS':'1'}
  result=subprocess.run([dart,'compile','kernel','-o',w/'fixture.dill',w/'driver.dart'],cwd=w,env=env,capture_output=True,text=True,timeout=90)
  diagnostics=result.stdout+result.stderr
  assert result.returncode!=0 and "String" in diagnostics and "return type 'int'" in diagnostics,diagnostics
  return dict(upstream=PIN,original_line=1970,parameter_id='Dart (var x = T())',control_source_sha256=sha(w/'svc.dart'),original_source_sha256=hashlib.sha256(literal.encode()).hexdigest(),compiler_sha256=sha(dart),returncode=result.returncode,diagnostics=diagnostics,driver_sha256=sha(__file__),selector_sha256=sha(H/'fixtures.cjs'),meaning='Existing native negative only; separate diagnostic mutation, no new original credit.')
if __name__=='__main__':
 up,dart,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(up,dart);out.write_text(json.dumps(m,indent=2)+'\n');print(m['returncode'],m['control_source_sha256'])
