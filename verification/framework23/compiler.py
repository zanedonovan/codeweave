"""Javac/actual Spring API bounds and separately explicitly targeted Kotlin/JVM compile, without a container or application run."""
import json,os,subprocess,sys,tempfile
from pathlib import Path
from evidence import BASE,H,sha,original,corrected,put
CHECK={'spring-context-6.2.8.jar':'1cf85780301b86f8d876a2dfbfbdd9ee187179cdb361337a2ba4ee56025f6432','spring-core-6.2.8.jar':'27f640340164d74a0e90ee176b75d5a18a93f82fa96f444a757acf0bf3ae7257','spring-tx-6.2.8.jar':'e2a7d229f39b79729e4fef093775d32a03c079e98e6f6c8fddf886700d9d05bf'}
def run(cmd):return subprocess.run(cmd,capture_output=True,text=True,timeout=60)
def measure(spring,kotlin,up):
    cp=os.pathsep.join(str(spring/k)for k in CHECK)
    assert {k:sha(spring/k)for k in CHECK}==CHECK
    upstream=(up/'__tests__/spring-event-synthesizer.test.ts').read_text()
    for path,s in original().items():assert "write('"+path+"', `"+s+"`);" in upstream,path
    outcomes={}
    with tempfile.TemporaryDirectory() as d:
        home=Path(d)
        def compile(title,files,expected):
            sd=home/title;out=sd/'out';out.mkdir(parents=True);put(sd,files)
            r=run(['javac','-XDrawDiagnostics','-proc:none','-cp',cp,'-d',str(out),*[str(sd/k)for k in sorted(files)]])
            assert (r.returncode==0)==(expected is None),(title,r.stderr)
            if expected:assert expected in r.stderr,(title,r.stderr)
            outcomes[title]=dict(ok=r.returncode==0,diagnostics=r.stderr.replace(d,'$TMP').splitlines())
            return out
        compile('literal',original(),'compiler.err.not.within.bounds')
        plain=original();del plain['shop/LegacyListener.java'];compile('annotated_pojo',plain,None)
        fixed=corrected();out=compile('subtype',fixed,None)
        cls=run(['java','-m','jdk.jdeps/com.sun.tools.javap.Main','-cp',str(out)+os.pathsep+cp,'-s','-p','shop.LegacyListener']);assert cls.returncode==0
        assert 'ApplicationListener<shop.OrderCancelledEvent>' in cls.stdout and '(Lorg/springframework/context/ApplicationEvent;)V' in cls.stdout and '(Lshop/OrderCancelledEvent;)V' in cls.stdout
        wrong=fixed|{'shop/DomainEvent.java':BASE.replace('org.springframework.context.ApplicationEvent','other.ApplicationEvent'),'other/ApplicationEvent.java':'package other; public class ApplicationEvent {public ApplicationEvent(Object source){}}'};compile('unrelated_ancestor',wrong,'compiler.err.not.within.bounds')
        bad=fixed|{'shop/LegacyListener.java':fixed['shop/LegacyListener.java'].replace('public void onApplicationEvent','private void onApplicationEvent')};compile('invalid_visibility',bad,'weaker.access')
        generic=fixed|{'shop/LegacyListener.java':fixed['shop/LegacyListener.java'].replace('public void onApplicationEvent','public <T> void onApplicationEvent')};compile('generic_method_is_not_override',generic,'compiler.err.does.not.override.abstract')
        # A standalone expect/actual token pair is not source proof of source-set selection.
        # Compile genuine author-selected JVM source sets separately, then remove the actual.
        kh=kotlin/'lib';assert sha(kh/'kotlin-compiler.jar')=='0885d5546e3a18d8509ae99aaf735decc7b88e0c33fc0287b5f74bc085a7cff5'
        kt=['java','-Djava.awt.headless=true','-cp',str(kh/'*'),'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler','-kotlin-home',str(kotlin),'-jvm-target','17']
        ver=next(l for l in run([*kt,'-version']).stderr.splitlines() if '2.2.21' in l)
        common=home/'commonMain/Platform.kt';jvm=home/'jvmMain/Platform.jvm.kt'
        put(home,{'commonMain/Platform.kt':'package com.example.shared\nexpect fun platformName(): String\n','jvmMain/Platform.jvm.kt':'package com.example.shared\nactual fun platformName(): String = "JVM"\n'})
        def kcompile(t,files):
            r=run([*kt,'-Xmulti-platform','-Xcommon-sources='+str(common),'-d',str(home/(t+'.jar')),*map(str,files)])
            return r.returncode,r.stderr.replace(d,'$TMP')
        kr,ke=kcompile('targeted',[common,jvm]);assert kr==0,ke
        jvm.write_text(jvm.read_text().replace('platformName()', 'otherName()'));ar,ae=kcompile('wrongActual',[common,jvm]);assert ar and ('actual' in ae.lower() and 'expect' in ae.lower()),ae
    return dict(driver_sha256=sha(__file__),fixture_driver_sha256=sha(H/'evidence.py'),source_sha256=sha(up/'__tests__/spring-event-synthesizer.test.ts'),spring_sha256=CHECK,javac=subprocess.check_output(['javac','-version'],text=True).strip(),outcomes=outcomes,compiled_contract=cls.stdout.strip(),kotlin=dict(version=ver,compiler_sha256=sha(kh/'kotlin-compiler.jar'),explicit_jvm=True,matched_diagnostics=ke.strip(),wrong_actual_rejected=bool(ar),wrong_actual_diagnostics=ae.strip()),scope='Compiler-declared relationships and JVM erasure; no Spring bean registration/event delivery and no inference about the unconfigured original KMP target.')
if __name__=='__main__':
    s,k,u,out=map(lambda a:Path(a).resolve(),sys.argv[1:]);m=measure(s,k,u);out.write_text(json.dumps(m,indent=2)+'\n');print({k:v['ok'] for k,v in m['outcomes'].items()},m['kotlin']['version'])
