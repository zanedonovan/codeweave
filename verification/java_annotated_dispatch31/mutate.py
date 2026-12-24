"""Selected faults in the actual combined cg-indexer, not a stand-in bridge.

Read-only Cargo 1.100 test-profile dependency artifacts are required. The exact
frozen tree and real integration test are compiled in a serial private temp
area; no Cargo or writes to the normal dependency cache or source checkout.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import tarfile
import tempfile
import time

SUBJECT='crates/indexer/src/java_wiring/dispatch.rs'
TEST='crates/indexer/tests/java_wiring.rs'
PRODUCT='c027f35a0a4e3f9f2e8644e2273f95a71dba5de8'
TREE='6c8a0fe0706c05e3ea4c82a8f9bb0a9d267f96c3'
SOURCE_SHA='e15d164fe66961bfe5f6a796f328a4dae348ae34088136cddec467d776afc05b'
FIXTURE_SHA='1bbe3c2789b8a5fccc836b8ae9522c73c8b41ba78c255923a2fa5d632ede2c16'
FIXTURE='crates/indexer/tests/fixtures/java_wiring/declared_p31.json'
TEST_FINGERPRINT='40bf5b62f0fce199'
INDEXER_FINGERPRINT='043a65b91e63c4c7'
SHAPES='annotated_dispatch::exact_annotated_java_contract_families_require_accessible_nominal_and_ordered_arguments'
COVERAGE='annotated_dispatch::synthetic_coverage_excludes_both_endpoints_and_required_nominal_then_explicitly_restores'
ASSERTION_SITES={SHAPES:69,COVERAGE:153}
ACCESS='if covered.contains(*path) || (target.package != u.package && !decl.public) {'
MAX_BYTES=300*1024**2
MIN_FREE=1024**3
FAULTS=(
    ('omit-provider-counterfeit','&& !self.source_names.contains(qualified)','&& true',SHAPES,'counterfeit_provider_with_trivia'),
    ('allow-inaccessible-type',ACCESS,'if covered.contains(*path) {',SHAPES,'inaccessible_cross_package'),
    ('fallback-same-arity','let (r, b) = implementations.get(&parameters)?;',
     'let (r, b) = implementations.get(&parameters).or_else(|| implementations.iter().find(|(p, (r, _))| p.len() == parameters.len() && *r == returns).map(|(_, pair)| pair))?;',
     SHAPES,'wrong_order_or_primitive'),
    ('ignore-covered-type',ACCESS,'if (false && covered.contains(*path)) || (target.package != u.package && !decl.public) {',COVERAGE,'src/main/java/api/Data.java'),
)

def sha_bytes(b):return hashlib.sha256(b).hexdigest()
def digest(p):
    with Path(p).open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def git(repo,*args):return subprocess.check_output(['git','-C',repo,*args])

def dependency_inputs(read_target):
    base=read_target.resolve()/'debug/build'
    head=base/'cg-indexer'/TEST_FINGERPRINT/'fingerprint/test-integration-test-java_wiring.json'
    assert head.is_file() and len(list(base.glob('cg-indexer/*/fingerprint/test-integration-test-java_wiring.json')))==1
    fingerprints={}
    for p in base.glob('*/*/fingerprint/lib-*'):
        if p.suffix:continue
        try:key=(p.name[4:],int.from_bytes(bytes.fromhex(p.read_text()),'little'))
        except ValueError:continue
        fingerprints.setdefault(key,[]).append(p)
    def fingerprint(name,h):
        rows=fingerprints.get((name,h),[])
        assert len(rows)==1,(name,'missing or ambiguous exact Cargo fingerprint')
        return rows[0]
    test=json.loads(head.read_bytes());index_h=next(h for _,name,_,h in test['deps']if name=='cg_indexer')
    index=fingerprint('cg_indexer',index_h)
    assert index.parent.parent.name==INDEXER_FINGERPRINT
    def artifact(fp,name):
        d=fp.parent.parent/'out';rows=list(d.glob('lib'+name+'-*.rlib')) or list(d.glob('lib'+name+'-*.so'))
        assert len(rows)==1 and rows[0].resolve().is_relative_to(base),(name,'unbound exact dependency')
        return rows[0]
    subject=artifact(index,'cg_indexer')
    def direct(fp):
        out={}
        for _,name,_,h in json.loads(fp.read_bytes())['deps']:
            if name=='build_script_build':continue
            assert name not in out
            out[name]=artifact(fingerprint(name,h),name)
        return out
    deps=direct(index.with_suffix('.json'));test_deps=direct(head)
    assert test_deps['cg_indexer']==subject
    # Resolve the full exact fingerprint dependency closure, not the hundreds
    # of library directories belonging to unrelated earlier profile builds.
    stack=[head];seen=set();library_fps=set()
    while stack:
        f=stack.pop()
        if f in seen:continue
        seen.add(f)
        for _,name,_,h in json.loads(f.read_bytes())['deps']:
            if name=='build_script_build':continue
            child=fingerprint(name,h)
            artifact(child,name)
            library_fps.add(child);stack.append(child.with_suffix('.json'))
    # Explicitly link the private replacement, not the original subject rlib.
    dirs=sorted({p.parent.parent/'out'for p in library_fps if p!=index})
    inputs={*seen,*library_fps,subject,*(head.parent.parent/'out').glob('java_wiring-*')}
    inputs={p for p in inputs if p.is_file() and p.suffix!='.d'}
    for d in dirs:
        inputs.update(p for p in d.iterdir()if p.is_file() and p.suffix in ('.rlib','.so','.rmeta'))
    assert all(p.resolve().is_relative_to(base)for p in inputs)
    def census():return {p.relative_to(base).as_posix():digest(p) for p in sorted(inputs)}
    return dirs,deps,test_deps,census,head,index,subject

def used_bytes(root):
    total=0
    for p in root.rglob('*'):
        try:
            if p.is_file():total+=p.stat().st_blocks*512
        except FileNotFoundError:
            # rustc/linker may unlink an observed intermediate concurrently.
            continue
    return total
class UndrainedGroup(RuntimeError):
    """The owned process group did not disappear; retain its private tree."""

def group_exists(pid):
    try:os.killpg(pid,0);return True
    except ProcessLookupError:return False
    except OSError as err:raise UndrainedGroup("private group identity unavailable") from err

def wait_group(proc,timeout):
    limit=time.monotonic()+timeout
    while True:
        proc.poll() # Reap our direct child even if a linker descendant remains.
        if not group_exists(proc.pid):return True
        if time.monotonic()>=limit:return False
        time.sleep(.05)

def stop_group(proc):
    for sig in (signal.SIGTERM,signal.SIGKILL):
        if not group_exists(proc.pid):proc.poll();return
        try:os.killpg(proc.pid,sig)
        except ProcessLookupError:proc.poll();return
        except OSError as err:raise UndrainedGroup("private group signal failed") from err
        if wait_group(proc,5):return
    raise UndrainedGroup('private compiler/test process group did not drain')

def run_command(argv,cwd,env,log,work,peak,timeout):
    start=time.monotonic()
    with log.open('wb')as output:
        proc=subprocess.Popen([str(x)for x in argv],cwd=cwd,env=env,stdout=output,stderr=subprocess.STDOUT,start_new_session=True)
        try:
            while True:
                live=used_bytes(work);peak[0]=max(peak[0],live)
                if live>MAX_BYTES or log.stat().st_size>16*1024**2 or shutil.disk_usage(work).free<MIN_FREE or time.monotonic()-start>timeout:
                    raise RuntimeError('private mutation storage reserve or timeout exceeded')
                rc=proc.poll()
                if rc is not None:
                    # No successful compiler/test credit if a direct child
                    # exits with a still-running descendant in its owned group.
                    if not wait_group(proc,1):
                        stop_group(proc)
                        raise RuntimeError('private command left a descendant')
                    return rc
                time.sleep(.25)
        finally:
            if group_exists(proc.pid):stop_group(proc)

def measure(a):
    repo=a.root.resolve();assert git(repo,'rev-parse',PRODUCT+'^{tree}').decode().strip()==TREE
    assert sha_bytes(git(repo,'show',PRODUCT+':'+SUBJECT))==SOURCE_SHA
    assert sha_bytes(git(repo,'show',PRODUCT+':'+FIXTURE))==FIXTURE_SHA
    dirs,deps,test_deps,census,head,index,subject=dependency_inputs(a.read_target)
    before=census();peak=[0];results=[]
    log_dir=a.out.parent/(a.out.stem+'-local-logs');log_dir.mkdir(exist_ok=False)
    work=Path(tempfile.mkdtemp(prefix='p31-java-mut-',dir='/tmp'));safe_cleanup=True
    try:
        assert shutil.disk_usage(work).free>=MIN_FREE+MAX_BYTES
        proc=subprocess.Popen(['git','-C',repo,'archive',PRODUCT,'crates/indexer'],stdout=subprocess.PIPE)
        try:
            with tarfile.open(fileobj=proc.stdout,mode='r|')as archive:archive.extractall(path=work,filter='data')
        finally:
            proc.stdout.close()
        assert proc.wait()==0
        crate=work/'crates/indexer';source=work/SUBJECT;original=source.read_text();assert digest(source)==SOURCE_SHA
        assert all(original.count(anchor)==1 for _,anchor,_,_,_ in FAULTS)
        assertions=(crate/'tests/java_wiring/annotated_dispatch.rs').read_text().splitlines()
        assert assertions[ASSERTION_SITES[SHAPES]-1].strip()=='assert_eq!(facts(&s), c.candidates, "{}", c.name);'
        assert assertions[ASSERTION_SITES[COVERAGE]-1].strip()=='assert!(facts(&covered).is_empty(), "{p}");'
        out=work/'subject';out.mkdir();rlib=out/'libcg_indexer.rlib';binary=out/'java_wiring'
        env=dict(os.environ,CARGO_MANIFEST_DIR=str(crate),TMPDIR=str(out),LLVM_PROFILE_FILE=os.devnull)
        shared=['rustc','--edition=2021','-C','debuginfo=0','-C','strip=debuginfo','--cap-lints','allow',*('-Ldependency='+str(d) for d in dirs)]
        def externs(items):return [part for name,path in sorted(items.items())for part in ('--extern',name+'='+str(path))]
        native_tests=dict(test_deps,cg_indexer=rlib)
        def compile_subject(label):
            binary.unlink(missing_ok=True);rlib.unlink(missing_ok=True)
            logs=[]
            for kind,command in [('library',[*shared,'--crate-name','cg_indexer','--crate-type=rlib','src/lib.rs','-o',rlib,*externs(deps)]),('test',[*shared,'--test','tests/java_wiring.rs','-o',binary,*externs(native_tests)])]:
                log=log_dir/(label+'-'+kind+'.log');rc=run_command(command,crate,env,log,work,peak,240)
                logs.append(dict(stage=kind,exit_code=rc,sha256=digest(log)))
                if rc!=0:raise RuntimeError(f'{label} {kind} compile failed; no kill credited')
            return dict(library_sha256=digest(rlib),test_binary_sha256=digest(binary),compile_logs=logs)
        def run_test(label,name,expected_failure=None):
            log=log_dir/(label+'.log');rc=run_command([binary,'--exact',name,'--nocapture','--test-threads=1'],crate,env,log,work,peak,120)
            text=log.read_text(errors='replace');m=re.search(r'test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out;',text)
            assert m,(label,'no real named test summary')
            status,passed,failed,ignored,measured,filtered=m.groups();assert int(passed)+int(failed)==1 and ignored==measured=='0'
            if expected_failure is None:assert rc==0 and status=='ok' and passed=='1'and f'test {name} ... ok' in text
            else:
                assert rc==101 and status=='FAILED' and failed=='1' and expected_failure in text and re.search(r'^    '+re.escape(name)+r'$',text,re.M) and f'tests/java_wiring/annotated_dispatch.rs:{ASSERTION_SITES[name]}:' in text and 'panicked at' in text,(label,'wrong failure')
            return dict(name=name,rc=rc,passed=int(passed),failed=int(failed),filtered=int(filtered),expected_assertion_marker=expected_failure,expected_assertion_line=ASSERTION_SITES[name] if expected_failure else None,actual_log_sha256=digest(log))
        baseline=dict(source_sha256=digest(source),**compile_subject('baseline'),tests=[run_test('baseline-shapes',SHAPES),run_test('baseline-coverage',COVERAGE)])
        for label,anchor,replacement,test,marker in FAULTS:
            amended=original.replace(anchor,replacement,1);source.write_text(amended)
            receipt=dict(id=label,source_sha256=digest(source),**compile_subject(label),test=run_test(label+'-assertion',test,marker),state='killed')
            results.append(receipt);source.write_text(original);assert digest(source)==SOURCE_SHA
            print(label,'actual named assertion failure',flush=True)
        # Recompile from the pristine restored source, not a stale baseline ELF.
        restored=dict(source_sha256=digest(source),**compile_subject('restored'),tests=[run_test('restored-shapes',SHAPES),run_test('restored-coverage',COVERAGE)])
        assert restored['source_sha256']==SOURCE_SHA
        assert census()==before,'normal dependency artifacts changed during isolated replay'
        assert sha_bytes(git(repo,'show',PRODUCT+':'+SUBJECT))==SOURCE_SHA
    except UndrainedGroup:
        safe_cleanup=False
        (log_dir/'retained-private-tree.txt').write_text(str(work)+'\n')
        raise
    finally:
        if safe_cleanup:shutil.rmtree(work)
    return dict(product=PRODUCT,tree=TREE,subject_path=SUBJECT,subject_sha256=SOURCE_SHA,fixture_sha256=FIXTURE_SHA,test_path=TEST,test_source_sha256=sha_bytes(git(repo,'show',PRODUCT+':'+TEST)),cargo_lock_sha256=sha_bytes(git(repo,'show',PRODUCT+':Cargo.lock')),driver_sha256=digest(__file__),rustc=subprocess.check_output(['rustc','--version'],text=True).strip(),cargo_test_fingerprint_sha256=digest(head),cargo_indexer_fingerprint_sha256=digest(index),cargo_indexer_rlib_sha256=digest(subject),read_dependency_sha256=before,maximum_sampled_private_bytes=peak[0],private_cap_bytes=MAX_BYTES,baseline=baseline,mutants=results,restored=restored,scope='Actual exact frozen production indexer and full integration-test binary linked against unchanged matching Cargo test-profile dependencies, serial isolated baseline two named tests then four individually compiling guard faults and pristine restored recompile/two named greens, only expected actual named assertion failures counted. Sampled private disk bound, not exhaustive mutation score.')

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for key in ('root','read-target','out'):p.add_argument('--'+key,type=Path,required=True)
    a=p.parse_args();result=measure(a);a.out.write_text(json.dumps(result,indent=2)+'\n');print('actual selected',len(result['mutants']),'of',len(FAULTS))
