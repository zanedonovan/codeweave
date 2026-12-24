"""Actual offline Kotlin/JVM and Java compiler/classfile review of inert RN sources."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
MODULE = HERE / 'fixture/android/bridge/BluetoothModule.kt'
PROVIDER = MODULE.with_name('BluetoothPackage.java')
PIN = {
    'react.module': '342ce53bc581c4ee81c816eb19faae39fa0bb9facb82b2ea5f975076a3b01b53',
    'react-release.aar': '6d93e66efd306c79dde36f9103f7f37248841fb96ea53a1ca5d837fdaf420adb',
    'react-classes.jar': '536e86df36390a5ab61e9114d0df69e4b6d7eaedb83e492e0aac44f6a2d616d2',
    'android.jar': '84072541cbb711eff89f7277100ff854929a446dba7ceb1b195c340e0b4fd3cb',
}
KOTLIN = '0885d5546e3a18d8509ae99aaf735decc7b88e0c33fc0287b5f74bc085a7cff5'


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def run(argv):
    return subprocess.run(argv, capture_output=True, text=True, timeout=90)


def output(argv):
    r = run(argv)
    assert r.returncode == 0, r.stderr
    return r.stdout


def measure(sdk, kotlin):
    assert {k: sha(sdk / k) for k in PIN} == PIN
    assert sha(kotlin / 'lib/kotlin-compiler.jar') == KOTLIN
    manifest = json.loads((sdk / 'react.module').read_text())
    assert any(v.get('sha256') == PIN['react-release.aar']
               for x in manifest['variants'] for v in x.get('files', []))
    with zipfile.ZipFile(sdk / 'react-release.aar') as jar:
        assert hashlib.sha256(jar.read('classes.jar')).hexdigest() == PIN['react-classes.jar']
    cp = ':'.join(str(sdk / p) for p in ('react-classes.jar', 'android.jar'))
    kotlin_cp = str(kotlin / 'lib/*')
    kcli = ['java', '-Djava.awt.headless=true', '-cp', kotlin_cp,
            'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler']
    ver = run(kcli + ['-version'])
    assert ver.returncode == 0 and '2.2.21' in ver.stdout + ver.stderr
    javap = ['java', '-m', 'jdk.jdeps/com.sun.tools.javap.Main']
    sdk_wrapper = output(javap + ['-cp', cp, '-p', '-c',
                   'com.facebook.react.bridge.JavaModuleWrapper'])
    sdk_method = output(javap + ['-cp', cp, '-p', '-c',
                   'com.facebook.react.bridge.JavaMethodWrapper'])
    wrapper_evidence = ['java/lang/Class.getDeclaredMethods', 'com/facebook/react/bridge/ReactMethod',
                        'java/lang/reflect/Method.getAnnotation', 'java/lang/reflect/Method.getName']
    assert all(x in sdk_wrapper for x in wrapper_evidence)
    assert 'com/facebook/react/bridge/Callback' in sdk_method
    cases = {}
    source = MODULE.read_text()
    with tempfile.TemporaryDirectory(prefix='rn28-compiler-') as name:
        base = Path(name)
        for key, text, expect in [
            ('valid', source, True),
            ('internal', source.replace('@ReactMethod fun startScan', '@ReactMethod internal fun startScan'), True),
            ('jvm_name', source.replace('@ReactMethod fun startScan', '@ReactMethod @JvmName("renamed") fun startScan'), True),
            ('alias_collision', source.replace('@ReactMethod fun startScan', '@ReactMethod @JvmName("stopScan") fun startScan'), True),
            ('alias_collision_escaped', source.replace('@ReactMethod fun startScan', '@ReactMethod @`JvmName`("stopScan") fun startScan'), True),
            ('alias_collision_qualified_trivia', source.replace('@ReactMethod fun startScan', '@ReactMethod @kotlin.jvm . JvmName("stopScan") fun startScan'), True),
            ('suspend', source.replace('@ReactMethod fun startScan', '@ReactMethod suspend fun startScan'), True),
            ('private', source.replace('@ReactMethod fun startScan', '@ReactMethod private fun startScan'), True),
            ('wrong_import', source.replace('com.facebook.react.bridge.ReactMethod', 'not.sdk.ReactMethod'), False),
            ('wrong_ctor', source.replace('ReactContextBaseJavaModule(ctx)', 'ReactContextBaseJavaModule("bad")'), False),
        ]:
            folder = base / key
            folder.mkdir()
            path = folder / 'BluetoothModule.kt'
            path.write_text(text)
            target = folder / 'classes'
            target.mkdir()
            comp = run(kcli + ['-kotlin-home', str(kotlin), '-jvm-target', '17',
                        '-classpath', cp, '-d', str(target), str(path)])
            assert (comp.returncode == 0) == expect, (key, comp.stderr)
            row = {'source_sha256': sha(path), 'compile_exit': comp.returncode}
            if not expect:
                # Match stable compiler evidence, never retain temporary diagnostics paths.
                needle = 'unresolved reference' if key == 'wrong_import' else 'argument type mismatch'
                assert needle.lower() in comp.stderr.lower(), (key, comp.stderr)
                row['actual_diagnostic_contains'] = needle
                cases[key] = row
                continue
            asm = output(javap + ['-cp', f'{target}:{cp}', '-p', '-v', '-s',
                         'com.example.BluetoothModule'])
            if key == 'valid':
                for signature, descriptor in [
                    ('startScan(com.facebook.react.bridge.Callback)', '(Lcom/facebook/react/bridge/Callback;)V'),
                    ('stopScan()', '()V'),
                    ('getName()', '()Ljava/lang/String;'),
                ]:
                    assert signature in asm and 'descriptor: ' + descriptor in asm
                # Runtime-visible actual SDK annotation on both exported methods.
                assert len(re.findall(r'(?m)^\s+com\.facebook\.react\.bridge\.ReactMethod\s*$', asm)) == 2
                provider_cp = f'{target}:{cp}:{kotlin / "lib/kotlin-stdlib.jar"}'
                javac = run(['javac', '-proc:none', '-cp', provider_cp, '-d', str(target), str(PROVIDER)])
                assert javac.returncode == 0, javac.stderr
                provider_asm = output(javap + ['-cp', provider_cp, '-p', '-c',
                                      'com.example.BluetoothPackage'])
                assert 'com/example/BluetoothModule' in provider_asm and 'java/util/Collections.singletonList' in provider_asm
                row.update(java_factory_compile_exit=javac.returncode,
                           export_annotation_count=2,
                           descriptors=['(Lcom/facebook/react/bridge/Callback;)V', '()V', '()Ljava/lang/String;'],
                           factory_constructs_exact_module=True)
            elif key == 'internal':
                assert re.search(r'public final void startScan\$[^ (]+\(', asm), asm
                row['mangled_export_name'] = True
            elif key == 'jvm_name':
                assert 'void renamed(com.facebook.react.bridge.Callback)' in asm
                row['alternate_jvm_name'] = 'renamed'
            elif key.startswith('alias_collision'):
                assert 'void stopScan(com.facebook.react.bridge.Callback)' in asm and 'void stopScan()' in asm
                assert len(re.findall(r'(?m)^\s+com\.facebook\.react\.bridge\.ReactMethod\s*$', asm))==2
                row['duplicate_reflected_name_distinct_descriptors']=True
            elif key == 'suspend':
                assert 'Lkotlin/coroutines/Continuation;' in asm
                row['continuation_descriptor'] = True
            else:
                assert 'private final void startScan(com.facebook.react.bridge.Callback)' in asm
                row['private_classfile_method'] = True
            cases[key] = row
    return {'driver_sha256': sha(__file__),
            'sdk_artifact_sha256': PIN, 'kotlin_compiler_sha256': KOTLIN,
            'kotlin_version': '2.2.21', 'java_version': run(['javac', '-version']).stdout.strip(),
            'fixture_sha256': {str(p.relative_to(HERE / 'fixture')): sha(p)
                               for p in sorted((HERE / 'fixture').rglob('*')) if p.is_file()},
            'sdk_reflection_checks': wrapper_evidence + ['com/facebook/react/bridge/Callback'],
            'cases': cases,
            'scope': 'Actual pinned ReactAndroid archive and extracted classes; compiler and javap on inert authored fixture only, no Android, React Native runtime, reflection invocation or host activation.'}


if __name__ == '__main__':
    sdk, kotlin, out = map(Path, sys.argv[1:])
    result = measure(sdk.resolve(), kotlin.resolve())
    out.write_text(json.dumps(result, indent=2) + '\n')
    print('compiler cases', len(result['cases']))
