#!/usr/bin/env python3
"""Real named tests on an isolated source/target copy. Never edit the checked-out project."""
import argparse, hashlib, json, os, shutil, subprocess, tempfile
from pathlib import Path
MUTANTS = [
  ("unconstructible-event-allowed","|| p.nonconstructible.contains(&event)","|| false",
   "unconstructible_event_or_abstract_listener_is_not_a_valid_receiver_even_with_registered_types"),
  ("non-laravel-composer-accepted","Some(false) => continue,",'Some(false) => "any composer file",',
   "original_fixture_six_then_remove_provider_retype_listener_and_reject_wrong_manifest"),
  ("duplicate-event-fqn-allowed","|| count(&event) > 1","|| false",
   "unrelated_fqns_duplicate_owners_and_shadowed_helpers_are_never_dispatch"),
]
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('repo',type=Path);p.add_argument('output',type=Path)
    p.add_argument('--scratch-parent',type=Path,help='Writable directory with sufficient temporary build space')
    a=p.parse_args();repo=a.repo.resolve()
    with tempfile.TemporaryDirectory(prefix='laravel-guards-',dir=a.scratch_parent) as k:
        root=Path(k)/'src';root.mkdir()
        for f in ('Cargo.toml','Cargo.lock'):shutil.copyfile(repo/f,root/f)
        shutil.copytree(repo/'crates',root/'crates',symlinks=True,ignore=shutil.ignore_patterns('target','__pycache__'))
        env=dict(os.environ,CARGO_TARGET_DIR=str(Path(k)/'build'),CARGO_BUILD_JOBS='2',CARGO_PROFILE_DEV_DEBUG='0',CARGO_PROFILE_TEST_DEBUG='0',CARGO_INCREMENTAL='0')
        module=root/'crates/indexer/src/laravel_events.rs';original=module.read_text()
        def run(case):
            r=subprocess.run(['cargo','test','--offline','--locked','-p','cg-indexer','--test','laravel_events',case,'--','--exact'],cwd=root,env=env,capture_output=True,text=True,timeout=900)
            return r.returncode,r.stdout+r.stderr
        out={'scope':'Three hand-selected real mutations in isolated module copies, no full mutation-coverage claim.',
             'per_input_sha256':{f:hashlib.sha256((root/f).read_bytes()).hexdigest() for f in ('crates/indexer/src/lib.rs','crates/indexer/src/laravel_events.rs','crates/indexer/src/laravel_events/php.rs','crates/indexer/tests/laravel_events.rs')},'results':[]}
        for label,old,new,case in MUTANTS:
            assert original.count(old)==1,label
            code,stream=run(case);assert code==0 and f'test {case} ... ok' in stream,stream[-2000:]
            module.write_text(original.replace(old,new))
            try:code,stream=run(case)
            finally:module.write_text(original)
            status='killed' if code!=0 and f'test {case} ... FAILED' in stream else ('survived' if code==0 else 'invalid')
            out['results'].append({'id':label,'test':case,'green':True,'mutant':status})
            print(label,status,flush=True)
            a.output.write_text(json.dumps(out,indent=2)+'\n')
            assert status=='killed',stream[-3000:]
if __name__=='__main__':main()
