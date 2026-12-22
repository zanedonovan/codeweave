#!/usr/bin/env python3
"""Measure three Android-selection counterfactuals without editing the shared source tree."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

STANDARD="standard_qualified_resource_roots_are_pruned_but_raw_and_lookalikes_are_not"
RESTORE="restore_a_default_with_ignore_negation_then_revoke_it_and_respect_explicit_exclude"
MUTANTS=(
    ("disable-default","ft.is_dir() && android_asset_dir(rel, &name)","false",STANDARD),
    ("drop-parent-scope",'parent.file_name() != Some(std::ffi::OsStr::new("res"))',"false",STANDARD),
    ("drop-ignore-file-restoration","if android_asset && ignored {","if android_asset {",RESTORE),
)


def run(repo):
    crate = repo/"crates/indexer"
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        shutil.copytree(crate/"src",work/"src")
        (work/"tests").mkdir()
        testfile=Path("tests/android_resource_selection.rs")
        shutil.copyfile(crate/testfile,work/testfile)
        manifest=(crate/"Cargo.toml").read_text().replace('name = "cg-indexer"','name = "cg-indexer-android-qa"')
        for dep in ("core","extract","kernel"):
            manifest=manifest.replace(f'path="../{dep}"',f'path={json.dumps(str(repo/"crates"/dep))}')
        (work/"Cargo.toml").write_text(manifest+'\n[lib]\nname="cg_indexer"\n[workspace]\n')
        shutil.copyfile(repo/"Cargo.lock",work/"Cargo.lock")
        env=dict(os.environ,CARGO_TARGET_DIR=str(repo/"target"),CARGO_INCREMENTAL="0",
                 CARGO_PROFILE_TEST_DEBUG="0",CARGO_PROFILE_DEV_DEBUG="0",CARGO_BUILD_JOBS="2")
        subprocess.run(["cargo","metadata","--offline","--format-version=1"],env=env,cwd=work,stdout=subprocess.DEVNULL,check=True)
        def probe(name, must_pass):
            p=subprocess.run(["cargo","test","--locked","--offline","--test","android_resource_selection",name,"--","--exact"],
                             capture_output=True,text=True,cwd=work,env=env,timeout=900)
            marker=f"test {name} ... "+("ok" if must_pass else "FAILED")
            if (p.returncode==0)!=must_pass or marker not in p.stdout:
                raise RuntimeError(f"mutant prerequisite or test assertion absent: {(p.stdout+p.stderr)[-1800:]}")
        src=work/"src/corpus.rs"; original=src.read_text()
        outcomes=[]
        for name in sorted({m[-1] for m in MUTANTS}): probe(name,True)
        for label,old,new,name in MUTANTS:
            if original.count(old)!=1: raise ValueError(f"stale mutation: {label}")
            src.write_text(original.replace(old,new))
            try: probe(name,False)
            finally: src.write_text(original)
            outcomes.append({"mutation":label,"case":name,"result":"killed"})
            print(label,"killed",flush=True)
        return {"source_sha256":hashlib.sha256(original.encode()).hexdigest(),
                "test_sha256":hashlib.sha256((work/testfile).read_bytes()).hexdigest(),
                "scope":"Three hand-selected behavior mutations; not exhaustive mutation coverage.",
                "green_baselines":2,"results":outcomes}


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--root",type=Path,required=True)
    p.add_argument("--output",type=Path,required=True);a=p.parse_args()
    a.output.write_text(json.dumps(run(a.root.resolve()),indent=2)+"\n")
