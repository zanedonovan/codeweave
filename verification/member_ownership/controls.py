#!/usr/bin/env python3
"""Check positive and negative annotation identity with javac and javap, never execute analyzed classes."""
import argparse,hashlib,json,re,sqlite3,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
VERSION='1.18.42'
DIGEST='3488a4e9994c26596baaceebee58cad36a50e3bdaec5be72b5834d3c3b560306'
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def run(cli,jar,legacy):
    assert sha(jar)==DIGEST
    java='java';javac=[java,'--add-modules','jdk.unsupported','-m','jdk.compiler/com.sun.tools.javac.Main'];javap=[java,'-m','jdk.jdeps/com.sun.tools.javap.Main']
    with tempfile.TemporaryDirectory() as td:
        tmp=Path(td);src=tmp/'src';db=tmp/'db';src.mkdir()
        sources={'audit/Getter.java':'package audit; public @interface Getter {}',
                 'a/Plain.java':'package a; @interface Getter {} @Getter class Plain { private int value; }',
                 'b/Other.java':'package b; @audit.Getter class Other { private String value; }',
                 'c/Real.java':'package c; import lombok.Getter; @Getter public class Real { private int value; }',
                 'd/Fully.java':'package d; @lombok.Getter public class Fully { private boolean active; }',
                 'e/OptOut.java':'package e; import lombok.Data; import lombok.Getter; import lombok.AccessLevel; @Data public class OptOut { @Getter(AccessLevel.NONE) private int value; }',
                 'f/Hand.java':'package f; import lombok.Getter; @Getter public class Hand { private int value; public int getValue() { return -1; } }'}
        def write(p,s):f=src/p;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(s)
        for p,s in sources.items():write(p,s)
        def bytecode(proc, suffix=""):
            out=tmp/(('proc' if proc else 'none') + suffix);out.mkdir()
            opts=['-processorpath',str(jar),'-processor','lombok.launch.AnnotationProcessorHider$AnnotationProcessor'] if proc else ['-proc:none']
            subprocess.run([*javac,'-classpath',str(jar),*opts,'-d',str(out),*[str(src/p)for p in sources]],check=True,capture_output=True,timeout=45)
            result={}
            for p in list(sources)[1:]:
                f=p[:-5].replace('/','.');lst=subprocess.check_output([*javap,'-p','-classpath',str(out),f],timeout=10).decode()
                result[p]=sorted(set(re.findall(r'\b(\w+)\(',lst)))
            return result
        off=bytecode(False);on=bytecode(True)
        for n in ('a/Plain.java','b/Other.java','e/OptOut.java'):assert 'getValue' not in off[n] and 'getValue' not in on[n]
        assert 'getValue' not in off['c/Real.java'] and 'getValue' in on['c/Real.java']
        assert 'isActive' not in off['d/Fully.java'] and 'isActive' in on['d/Fully.java']
        assert 'getValue' in on['f/Hand.java'] and 'getValue' in off['f/Hand.java']
        def snapshot(verb):
            subprocess.run([cli,'--db',db,'--repo','proof',verb,src,'--json'],check=True,capture_output=True,timeout=45)
            with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
                assert not c.execute('SELECT 1 FROM file WHERE source IS NOT NULL').fetchone()
                fs=[json.loads(i)for i, in c.execute('SELECT data FROM file ORDER BY path')]
            return {f['path']:[{'name':n['name'],'modeled':(n['metadata']or{}).get('model'),'processorVerified':(n['metadata']or{}).get('processorVerified')}for n in f['nodes']if n['kind']=='method' and n['name'] in ('getValue','isActive')]for f in fs}
        cold=snapshot('index');assert snapshot('sync')==cold
        for n in ('a/Plain.java','b/Other.java','e/OptOut.java'):assert bool(cold[n])==legacy,(n,cold)
        for n in ('c/Real.java','d/Fully.java'):
            assert len(cold[n])==1
            if not legacy:assert cold[n][0]['modeled']=='lombok-source-projection' and cold[n][0]['processorVerified'] is False
        assert cold['f/Hand.java']==[dict(name='getValue',modeled=None,processorVerified=None)]
        write('c/Real.java',sources['c/Real.java'].replace('import lombok.Getter','import audit.Getter'))
        changed=snapshot('sync');assert bool(changed['c/Real.java'])==legacy
        # These are independent post-snapshot changes: configuration is not
        # source code, and same-package namespace shadowing is a separate TU.
        write('c/Real.java',sources['c/Real.java'])
        assert snapshot('sync')==cold
        write('c/lombok.config','lombok.accessors.fluent = true\n')
        configured=snapshot('sync')
        assert bool(configured['c/Real.java'])==legacy and configured['d/Fully.java']==cold['d/Fully.java']
        fluent=bytecode(True, 'Fluent')['c/Real.java']
        assert 'value' in fluent and 'getValue' not in fluent
        (src/'c/lombok.config').unlink();assert snapshot('sync')==cold
        write('provider/Getter.java','package lombok; public @interface Getter {}')
        counterfeit=snapshot('sync')
        assert bool(counterfeit['c/Real.java'])==legacy and bool(counterfeit['d/Fully.java'])==legacy
        # Explicit source + disabled processing: a counterfeit annotation
        # does not synthesize methods. Never run any of the authored classes.
        spoof=tmp/'spoof';spoof.mkdir()
        subprocess.run([*javac,'-proc:none','-d',str(spoof),str(src/'provider/Getter.java'),str(src/'c/Real.java')],capture_output=True,check=True)
        assert 'getValue(' not in subprocess.check_output([*javap,'-p','-classpath',str(spoof),'c.Real']).decode()
        (src/'provider/Getter.java').unlink();assert snapshot('sync')==cold
        # Java package coordinates can contain comments and whitespace. The
        # first *identifier* is the namespace, not a dot-delimited text prefix.
        nested='package lombok /* trivia */ . extern . slf4j; public @interface Slf4j {}'
        write('provider/Slf4j.java',nested)
        write('c/Logged.java','package c; @lombok.extern.slf4j.Slf4j class Logged {}')
        subprocess.run([*javac,'-proc:none','-d',str(spoof),str(src/'provider/Slf4j.java'),str(src/'c/Logged.java')],capture_output=True,check=True)
        assert not re.search(r'\blog;',subprocess.check_output([*javap,'-p','-classpath',str(spoof),'c.Logged']).decode())
        def modeled_log():
            snapshot('sync')
            with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
                return c.execute("SELECT COUNT(*) FROM node WHERE path='c/Logged.java' AND name='log'").fetchone()[0]
        assert bool(modeled_log())==legacy
        (src/'provider/Slf4j.java').unlink();assert modeled_log()==1
        bad='package c; import lombok.Builder; @Builder class Thing {int value;} class Use {Thing make(){return Thing.builder();}}'
        file=src/'c/Thing.java';file.write_text(bad)
        cmd=[*javac,'-classpath',str(jar),'-processor','lombok.launch.AnnotationProcessorHider$AnnotationProcessor','-d',str(tmp/'proc'),str(file)]
        assert subprocess.run(cmd,capture_output=True,timeout=30).returncode!=0
        file.write_text(bad.replace('return Thing.builder();','return Thing.builder().value(1).build();'))
        subprocess.run(cmd,capture_output=True,check=True,timeout=30)
        return dict(cli_sha256=sha(cli),script_sha256=sha(Path(__file__)),processor=dict(version=VERSION,sha256=DIGEST,origin=['https://repo.maven.apache.org/maven2/org/projectlombok/lombok/1.18.42/lombok-1.18.42.jar','https://projectlombok.org/downloads/lombok-1.18.42.jar']),javac=subprocess.check_output([*javac,'-version']).decode().strip(),source_sha256={k:hashlib.sha256(v.encode()).hexdigest()for k,v in sources.items()},without_processing=off,with_processing=on,published_cold=cold,stable_warm=True,rebinding_after_edit=changed['c/Real.java'],configured_methods=fluent,config_veto_reverted=True,source_provider_veto_reverted=True,nested_provider_with_trivia_tested=True,bare_builder_wrong_return_rejected=True,corrected_builder_compiles=True,source_retained=False)
if __name__=='__main__':
    a=argparse.ArgumentParser()
    for k in ('cli','jar','out'):a.add_argument(k,type=Path)
    a.add_argument('--legacy',action='store_true');p=a.parse_args();p.out.write_text(json.dumps(run(p.cli.resolve(),p.jar.resolve(),p.legacy),indent=2)+'\n')
