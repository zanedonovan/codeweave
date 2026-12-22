#!/usr/bin/env python3
"""Isolated scheduler mutations; no edits to the real checkout or shared build target."""
import argparse,hashlib,json,os,shutil,subprocess,tempfile,tomllib
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]; SOURCE=ROOT/'crates/cli/src/watch_queue.rs'
MUTANTS={
    'clear_newer_observation':('entry.generation > fence','false && entry.generation > fence','another_edit_to_the_same_path_survives_the_previous_publication_fence'),
    'forget_unhandled_gap':('s.full.is_some_and(|g| g <= fence)','s.full.is_some()','overflow_and_a_new_full_invalidation_during_batch_are_not_erased_by_success'),
    'busy_as_success':('Outcome::Busy => Notice::SuppressBusy','Outcome::Busy => Notice::Complete','new_events_do_not_spin_busy_retries_and_success_resets_the_backoff'),
}
def run():
    source=SOURCE.read_text();locked=tomllib.loads((ROOT/'Cargo.lock').read_text())
    vers={p['name']:p['version'] for p in locked['package'] if p['name'] in ('serde_json','tokio')}
    with tempfile.TemporaryDirectory() as work:
        cwd=Path(work);pr=cwd/'src';pr.mkdir()
        (cwd/'Cargo.toml').write_text('[package]\nname="watch-queue-check"\nversion="0.0.0"\nedition="2021"\n'
          +f'[dependencies]\nserde_json="={vers["serde_json"]}"\ntokio={{version="={vers["tokio"]}",features=["macros","rt","sync","time"]}}\n'
          +'[features]\nverification-probes=[]\n')
        p=pr/'lib.rs';p.write_text(source)
        env=dict(os.environ,CARGO_TARGET_DIR=str(cwd/'target'),CARGO_INCREMENTAL='0',CARGO_PROFILE_TEST_DEBUG='0',CARGO_BUILD_JOBS='2')
        subprocess.run(['cargo','generate-lockfile','--offline'],cwd=cwd,env=env,check=True)
        args=['cargo','test','--offline','--locked','--lib']
        def execute(extra):
            return subprocess.run(args+extra,cwd=cwd,env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=140)
        original=execute([]);assert original.returncode==0 and '3 passed; 0 failed' in original.stdout,original.stdout[-1800:]
        rows=[]
        for name,(before,after,test) in MUTANTS.items():
            assert source.count(before)==1,(name,before)
            p.write_text(source.replace(before,after))
            r=execute(['tests::'+test,'--','--exact'])
            assert r.returncode==101 and f'tests::{test} ... FAILED' in r.stdout and '0 passed; 1 failed' in r.stdout,r.stdout[-1800:]
            rows.append(dict(name=name,old=before,new=after,killed_by='tests::'+test))
        return dict(compiler=subprocess.check_output(['rustc','--version'],text=True).strip(),packages=vers,
                    source_sha256=hashlib.sha256(source.encode()).hexdigest(),baseline_passed=3,mutants=rows)
if __name__=='__main__':
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',type=Path,required=True)
    opt=ap.parse_args();d=run();opt.out.write_text(json.dumps(d,indent=2)+'\n');print('3/3 named source mutations detected')
