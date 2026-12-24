"""Three selected compiled repair guards. Isolated owner branch only.
No infrastructure failures or non-executed tests counted as kills.
"""
from pathlib import Path
import argparse
import hashlib
import json
import os
import re
import shutil
import signal
import stat
import subprocess
import time

SOURCE='crates/core/src/repair_derived.rs'
TEST='repair_derived::tests::'
POSITIVE=TEST+'same_revision_projection_repair_is_atomic_for_pinned_and_fresh_readers'
CASES=(
 ('same-connection-data-version','fn data_version(db: &Connection) -> Result<i64> {\n    Ok(db.pragma_query_value(None, "data_version", |r| r.get(0))?)\n}', 'fn data_version(db: &Connection) -> Result<i64> {\n    let _ = db; Ok(0)\n}',TEST+'same_revision_external_commit_is_not_authority_to_overwrite','called `Result::unwrap_err()` on an `Ok` value'),
 ('target-orphan-ref-cleanup','tx.execute("DELETE FROM ref WHERE repo=?", [repo])?;', '// selected fault: omit explicit target orphan ref cleanup',POSITIVE,'incomplete derived repair'),
 ('same-revision-noop','candidate(&publication, &old, repo, version)?;', 'candidate(&publication, &old, repo, version)?;\n        if publication.snapshot.revision == revision { return Ok(output); }',POSITIVE,'left: (0, 2, 2)'),
)

def sha_bytes(b):return hashlib.sha256(b).hexdigest()
def sha(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def git(root,*args):return subprocess.check_output(['git','-C',root,*args],text=True).strip()
def active_group(group):
    found=[]
    for f in Path('/proc').glob('[0-9]*/stat'):
        try:v=f.read_text().rsplit(')',1)[1].split()
        except (OSError,IndexError):continue
        if len(v)>3 and v[0]!='Z'and int(v[2])==int(v[3])==group:found.append(f.parent.name)
    return found

def drain(child):
    for sig,sec in ((signal.SIGTERM,8),(signal.SIGKILL,12)):
        if child.poll() is not None and not active_group(child.pid):return
        try:os.killpg(child.pid,sig)
        except ProcessLookupError:pass
        until=time.monotonic()+sec
        while time.monotonic()<until:
            if child.poll() is not None and not active_group(child.pid):return
            time.sleep(.1)
    assert child.poll() is not None and not active_group(child.pid),'owned child group remains active; stop before source restoration'

def main(root,target,work,out):
    root=root.resolve(strict=True);target=target.resolve(strict=True);work=work.resolve(strict=True)
    assert root.name=='p31-store-worktree'and target.name=='p31-target'and root.parent==target.parent==work.parent
    commit=git(root,'rev-parse','HEAD');assert commit=='4d3438a29de2cf90825a2ab0ae82ca5da25c37f1'
    assert not git(root,'status','--porcelain','--untracked-files=no')
    source=root/SOURCE;original=source.read_bytes();mode=stat.S_IMODE(source.stat().st_mode);assert not source.is_symlink() and source.stat().st_nlink==1
    assert original==subprocess.check_output(['git','-C',root,'show',commit+':'+SOURCE])
    env=dict(os.environ,CARGO_TARGET_DIR=str(target),CARGO_INCREMENTAL='0',CARGO_BUILD_JOBS='2',CARGO_PROFILE_DEV_DEBUG='0',CARGO_PROFILE_TEST_DEBUG='0')
    assert not any(k in env for k in ('LLVM_PROFILE_FILE','RUSTFLAGS','CARGO_ENCODED_RUSTFLAGS'))
    flags=['cargo','test','--locked','--offline','-p','cg-core','--lib']
    rows=[];owned=None
    def capacity():assert shutil.disk_usage(root).free>=2_800_000_000 and shutil.disk_usage('/tmp').free>=4_600_000_000,'mutation capacity hold'
    def run(label,test):
        nonlocal owned
        capacity();log=work/(label+'.log');timed=False;residual=False
        with log.open('xb') as f:
            child=subprocess.Popen([*flags,test,'--','--exact'],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,start_new_session=True);owned=child.pid
            try:rc=child.wait(timeout=180)
            except subprocess.TimeoutExpired:timed=True;drain(child);rc=child.returncode
            if active_group(child.pid):residual=True;drain(child)
            assert child.poll()is not None and not active_group(child.pid);owned=None;f.flush();os.fsync(f.fileno())
        text=log.read_text(errors='replace');match=re.findall(r'^\s*Running unittests src/lib\.rs \(([^\n]+)\)\s*$',text,re.M)
        executed=bool(re.search(r'^\s*Finished `test` profile .* target\(s\) in ',text,re.M))and len(match)==1 and Path(match[0]).is_relative_to(target)
        return {'actual_child_exit':rc,'timeout':timed,'owned_group_drained':True,'unexpected_remaining_descendants':residual,'compiled_test_target':executed,'log_sha256':sha(log)},text
    def green(r,t,test):return r['actual_child_exit']==0 and not r['timeout']and not r['unexpected_remaining_descendants']and r['compiled_test_target']and 'test '+test+' ... ok'in t and 'test result: ok. 1 passed; 0 failed'in t
    def killed(r,t,test,proof):return r['actual_child_exit']==101 and not r['timeout']and not r['unexpected_remaining_descendants']and r['compiled_test_target']and 'test '+test+' ... FAILED'in t and 'test result: FAILED. 0 passed; 1 failed'in t and 'panicked at crates/core/src/repair_derived.rs:'in t and proof in t
    for label,before,after,test,proof in CASES:
        capacity();b=before.encode();a=after.encode();assert original.count(b)==1 and a not in original
        # Same target may hold another source-path variant. Update mtime only;
        # require actual exact named compilation/execution on this owner branch.
        for p in (root/'crates/core/src/lib.rs',root/'crates/core/src/store.rs',source):os.utime(p,None)
        baseline,bt=run(label+'-baseline',test);assert green(baseline,bt,test),(label,'baseline not green')
        mutant=original.replace(b,a);assert mutant!=original
        try:
            source.write_bytes(mutant);assert source.read_bytes()==mutant
            result,mt=run(label+'-mutant',test)
            outcome='killed'if killed(result,mt,test,proof)else 'unqualified'
        finally:
            assert owned is None or not active_group(owned),'active owned build; preserve source until drained'
            source.write_bytes(original);source.chmod(mode)
        assert source.read_bytes()==original and stat.S_IMODE(source.stat().st_mode)==mode and not git(root,'status','--porcelain','--untracked-files=no')
        restored,rt=run(label+'-restored',test)
        rows.append({'fault':label,'native_test':test,'original_source_sha256':sha_bytes(original),'mutated_source_sha256':sha_bytes(mutant),'actual_baseline':baseline,'actual_mutant':result,'actual_restored':restored,'actual_outcome':outcome,'named_discriminating_assertion':proof if outcome=='killed'else None,'restored_green':green(restored,rt,test)})
        assert rows[-1]['actual_outcome']=='killed'and rows[-1]['restored_green'],(label,'unqualified actual fault')
    assert sha(source)==sha_bytes(original) and not git(root,'status','--porcelain','--untracked-files=no')
    report={'source_commit':commit,'driver_sha256':sha(Path(__file__)),'cargo_lock_sha256':sha(root/'Cargo.lock'),'source_sha256':sha(source),'source_mode_restored':stat.S_IMODE(source.stat().st_mode)==mode,'results':rows,'scope':'Three actual selected compiling core mutations, named baseline/mutant/assertion/restored execution in isolated owner subject. No historical replacement or whole-program adequacy claim.'}
    with out.open('x') as f:json.dump(report,f,indent=2);f.write('\n');f.flush();os.fsync(f.fileno())
    print(len(rows),'actual selected compiling kills and restored named baselines')

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--root',type=Path,required=True);p.add_argument('--target',type=Path,required=True);p.add_argument('--work',type=Path,required=True);p.add_argument('--out',type=Path,required=True);a=p.parse_args();main(a.root,a.target,a.work,a.out)
