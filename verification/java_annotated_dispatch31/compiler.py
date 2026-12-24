"""Compile literal pinned Java #327 and authored declaration controls, never run classes."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

HERE=Path(__file__).resolve().parent
FIXTURE=HERE.parents[1]/'crates/indexer/tests/fixtures/java_wiring/declared_p31.json'
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
SOURCE_SHA='0d0c1e3e000cdfac19a0ed9a2527d7fa58d200c78b7ca403b84373f482e0d117'
SIGNER='4F7E32D440EF90A83011A8FC6425559C47CC79C4'
JARS={'spring-context-6.2.8.jar':'1cf85780301b86f8d876a2dfbfbdd9ee187179cdb361337a2ba4ee56025f6432','spring-core-6.2.8.jar':'27f640340164d74a0e90ee176b75d5a18a93f82fa96f444a757acf0bf3ae7257','javax.annotation-api-1.3.2.jar':'e04ba5195bcd555dc95650f7cc614d151e4bcd52d29a10b8aa2197f3ab89ab9b'}
def digest(p):
    with Path(p).open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def input_hashes(cfg):return {p:hashlib.sha256(v.encode()).hexdigest() for p,v in cfg.items()}
def literal(up):
    src=subprocess.check_output(['git','-C',str(up),'show',PIN+':__tests__/frameworks-integration.test.ts'])
    assert hashlib.sha256(src).hexdigest()==SOURCE_SHA
    return json.loads(subprocess.check_output(['node',HERE/'literal.cjs',up],input=src))
def authenticate(root):
    receipt=json.loads((root/'javax-auth.json').read_text())
    assert receipt['signer_fingerprint']==SIGNER
    assert receipt['sha256']['javax.annotation-api-1.3.2.jar']==JARS['javax.annotation-api-1.3.2.jar']
    assert {p:digest(root/p) for p in receipt['sha256']}==receipt['sha256']
    assert (root/'jmeter-key.fingerprints').read_text().strip().upper()==SIGNER
    with tempfile.TemporaryDirectory() as h:
        ring=Path(h)/'keyring.gpg'
        subprocess.run(['gpg','--homedir',h,'--batch','--dearmor','-o',ring,root/'jmeter-public-key.asc'],check=True,capture_output=True)
        status=subprocess.check_output(['gpg','--homedir',h,'--batch','--no-default-keyring','--keyring',ring,'--no-auto-key-retrieve','--trust-model','always','--status-fd','1','--verify',root/'javax.annotation-api-1.3.2.jar.asc',root/'javax.annotation-api-1.3.2.jar'],stderr=subprocess.PIPE,text=True)
        assert '[GNUPG:] VALIDSIG '+SIGNER+' ' in status
    return digest(root/'javax-auth.json')
def compile_sources(files,classpath):
    with tempfile.TemporaryDirectory()as work:
        d=Path(work);classes=d/'classes';classes.mkdir();src=[]
        for p,v in files.items():
            if not p.endswith('.java'):continue
            target=d/p;target.parent.mkdir(parents=True,exist_ok=True);target.write_bytes(v.encode());src.append(target)
        args=['javac','-encoding','UTF-8','-proc:none','-XDrawDiagnostics','-cp',classpath,'-d',classes,*sorted(src)]
        r=subprocess.run(args,capture_output=True,text=True,timeout=60)
        if r.returncode:return False,r.stderr.replace(work,'$TMP').splitlines(),{}
        outputs={}
        for f in sorted(classes.rglob('*.class')):
            if '$' in f.name:continue
            name=f.relative_to(classes).as_posix().removesuffix('.class').replace('/','.')
            raw=subprocess.check_output(['java','-m','jdk.jdeps/com.sun.tools.javap.Main','-cp',str(classes)+os.pathsep+classpath,'-s','-c','-v',name],text=True,timeout=60)
            outputs[name]=raw.replace(work,'$TMP')
        return True,r.stderr.replace(work,'$TMP').splitlines(),outputs

def measure(up,spring,javax):
    paths=[spring/p if p.startswith('spring-')else javax/p for p in JARS]
    assert {p.name:digest(p)for p in paths}==JARS
    auth=authenticate(javax)
    cp=os.pathsep.join(map(str,paths))
    original=literal(up);ok,diag,bytecode=compile_sources(original,cp);assert ok,diag
    impl=bytecode['com.example.user.service.impl.UserServiceImpl'];bo=bytecode['com.example.user.bo.UserBO'];action=bytecode['com.example.user.action.UserAction']
    assert 'implements com.example.user.service.UserService' in impl and 'org.springframework.stereotype.Service(' in impl and 'descriptor: ()V' in impl
    assert 'invokeinterface' in bo and 'InterfaceMethod com/example/user/service/UserService.toLogin:()V' in bo
    assert 'Method com/example/user/bo/UserBO.toLogin2:()V' in action
    terms=('implements com.example.user.service.UserService','org.springframework.stereotype.Service(','invokeinterface','Method com/example/user/bo/UserBO.toLogin2:()V','descriptor: ()V')
    original_receipt=dict(input_sha256=input_hashes(original),compile_success=True,actual_lines={fq:[l.strip() for l in text.splitlines() if any(t in l for t in terms)]for fq,text in bytecode.items()})
    controls=[]
    for row in json.loads(FIXTURE.read_text()):
        passed,diagnostics,output=compile_sources(row['files'],cp)
        assert passed==row['compiler_accepts'],(row['name'],passed,diagnostics)
        selected={}
        if passed and row['candidates']:
            driver='api.Driver' if row['name']=='same_package_private_nominal' else 'impl.Driver'
            raw=output[driver];assert 'implements api.Port' in raw
            selected=[l.strip()for l in raw.splitlines()if ('implements api.Port {')in l or 'descriptor: 'in l]
            if row['name'] in ('qualified_literal_overloads','same_package_private_nominal','unannotated_typed_overloads'):
                assert '(ILapi/Data;)Lapi/Data;'in raw and '(Lapi/Data;I)I'in raw
        controls.append(dict(name=row['name'],input_sha256=input_hashes(row['files']),actual_compile_success=passed,diagnostics=diagnostics,observed_descriptors=selected))
    return dict(upstream=PIN,source_sha256=SOURCE_SHA,driver_sha256=digest(__file__),static_literal_selector_sha256=digest(HERE/'literal.cjs'),fixture_sha256=digest(FIXTURE),javac=subprocess.check_output(['javac','-version'],text=True).strip(),classpath_sha256=JARS,javax_auth_receipt_sha256=auth,original=original_receipt,controls=controls,scope='Actual javac -proc:none and javap, no application execution, annotation processor, Spring startup, runtime injection or dispatch proof.')
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for k in ('upstream','spring','javax','out'):p.add_argument('--'+k,type=Path,required=True)
    a=p.parse_args();r=measure(a.upstream.resolve(),a.spring.resolve(),a.javax.resolve());a.out.write_text(json.dumps(r,indent=2)+'\n');print('original compiled; authored actual',len(r['controls']),sum(x['actual_compile_success']for x in r['controls']))
