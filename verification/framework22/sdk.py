"""Offline authentic Kit manifest/component checks and ReactAndroid classfile/compiler checks."""
import hashlib,json,shutil,subprocess,sys,tempfile,zipfile
from pathlib import Path
H=Path(__file__).resolve().parent
def sha(f):
    with open(f,'rb')as a:return hashlib.file_digest(a,'sha256').hexdigest()
def measure(deps):
    pinned={'react.module':'342ce53bc581c4ee81c816eb19faae39fa0bb9facb82b2ea5f975076a3b01b53','react-release.aar':'6d93e66efd306c79dde36f9103f7f37248841fb96ea53a1ca5d837fdaf420adb','react-classes.jar':'536e86df36390a5ab61e9114d0df69e4b6d7eaedb83e492e0aac44f6a2d616d2','android.jar':'84072541cbb711eff89f7277100ff854929a446dba7ceb1b195c340e0b4fd3cb'}
    assert {k:sha(deps/k)for k in pinned}==pinned
    manifest=json.loads((deps/'react.module').read_text())
    assert any(f.get('sha256')==pinned['react-release.aar'] and f['name'].endswith('-release.aar')for v in manifest['variants']for f in v.get('files',[]))
    with zipfile.ZipFile(deps/'react-release.aar')as z:assert hashlib.sha256(z.read('classes.jar')).hexdigest()==pinned['react-classes.jar']
    assert sha(deps/'package-lock.json')==sha(H/'sdk/package-lock.json')
    lock=json.loads((deps/'package-lock.json').read_text())['packages']
    versions={k:json.loads((deps/'node_modules'/k/'package.json').read_text())['version'] for k in ('@sveltejs/kit','svelte','vite','@sveltejs/vite-plugin-svelte')}
    assert all(v==lock['node_modules/'+k]['version']for k,v in versions.items())
    kit_sources={str(k):sha(deps/k)for k in map(Path,['node_modules/@sveltejs/kit/src/core/config/index.js','node_modules/@sveltejs/kit/src/core/sync/create_manifest_data/index.js','node_modules/svelte/src/compiler/index.js'])}
    with tempfile.TemporaryDirectory()as d:
        src=Path(d);(src/'node_modules').symlink_to(deps/'node_modules',target_is_directory=True)
        for f in ('package.json','check.mjs'):shutil.copyfile(H/'sdk'/f,src/f)
        web=json.loads(subprocess.check_output(['node',src/'check.mjs'],timeout=30))
        cp=str(deps/'react-classes.jar')+':'+str(deps/'android.jar')
        module=H/'sdk/BatteryModule.java';provider=H.parents[1]/'crates/indexer/tests/fixtures/rn_events/BatteryPackage.java'
        def compile(source):return subprocess.run(['javac','-proc:none','-cp',cp,'-d',str(src),str(source),str(provider)],capture_output=True,text=True,timeout=30)
        passed=compile(module);assert passed.returncode==0,passed.stderr
        asm=subprocess.check_output(['java','-m','jdk.jdeps/com.sun.tools.javap.Main','-cp',str(src)+':'+cp,'-p','-c','com.example.BatteryModule'],text=True,timeout=30)
        sites=['getReactApplicationContext:()Lcom/facebook/react/bridge/ReactApplicationContext;','sendEvent:(Lcom/facebook/react/bridge/ReactContext;Ljava/lang/String;Ljava/lang/Object;)V','ReactContext.getJSModule:(Ljava/lang/Class;)Lcom/facebook/react/bridge/JavaScriptModule;','DeviceEventManagerModule$RCTDeviceEventEmitter.emit:(Ljava/lang/String;Ljava/lang/Object;)V']
        assert all(s in asm for s in sites)
        bad=src/'BatteryModule.java';bad.write_text(module.read_text().replace('.emit(event, data)','.emit(data, event)'));rejected=compile(bad)
        assert rejected.returncode and 'Object cannot be converted to String' in rejected.stderr,rejected.stderr
    return dict(driver_sha256=sha(__file__),fixture_sha256={k:sha(H/'sdk'/k)for k in ('BatteryModule.java','check.mjs','package.json','package-lock.json')},provider_sha256=sha(provider),references=['https://repo.maven.apache.org/maven2/com/facebook/react/react-android/0.74.0/','https://repo.maven.apache.org/maven2/com/google/android/android/4.1.1.4/'],artifact_sha256=pinned,npm_versions=versions,npm_package_integrity={k:lock['node_modules/'+k]['integrity']for k in versions},kit_source_sha256=kit_sources,kit=web,javac=subprocess.check_output(['javac','-version'],text=True).strip(),javac_warning=passed.stderr.strip(),invocations=sites,swapped_payload_rejected=True,scope='Official Kit and Svelte scan/compile inert files; real Java type and bytecode check against extracted ReactAndroid classes; no build hooks, Android or HTTP deployment.')
if __name__=='__main__':
    where,out=map(lambda x:Path(x).resolve(),sys.argv[1:]);v=measure(where);out.write_text(json.dumps(v,indent=2)+'\n');print(v['kit']['routes'],v['invocations'])
