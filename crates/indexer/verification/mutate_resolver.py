#!/usr/bin/env python3
"""Change each real guard in isolation and require a named passing test to fail."""
import argparse
import json
import os
import subprocess
import tempfile
from pathlib import Path

MUTANTS = [
    ("factory/no-shadow-veto","factories.rs","if shadow.contains(head)","if false",
     "factories","go_factory_uses_only_single_local_type_in_its_package_and_unique_promotion"),
    ("workspace/duplicate-package-first","project_paths.rs","if dirs.len() != 1 {","if dirs.is_empty() {",
     "quality_guards","pnpm_literal_membership_and_subpath_cannot_escape_or_choose_excluded_decoy"),
    ("celery/accept-any-function","resolution.rs",'n.metadata["celeryTask"] == true',"true",
     "web_routes","celery_requires_an_actual_task_and_the_callers_import_scope"),
    ("goframe/select-first-handler","goframe.rs","if matches.len() == 1 {","if !matches.is_empty() {",
     "goframe","route_to_handler_uses_import_identity_and_only_input_type"),
    ("lua/ignore-rebindings","lua_tables.rs","if path.len() < 2 || prefixes(&path, &excluded) {","if path.len() < 2 {",
     "lua_table","same_local_table_only_and_no_edges_after_mutation_or_shadow"),
]


def run(revision, repo, work, output):
    repo = repo.resolve()
    commit = subprocess.check_output(["git","-C",str(repo),"rev-parse","--verify",revision+"^{commit}"],text=True).strip()
    result={"scope":"Five hand-authored resolver guard mutants, whole-function semantic assertions; not all possible mutations.",
            "commit":commit, "baseline":{}, "mutants":[]}
    root=work/"snapshot"
    subprocess.run(["git","clone","--quiet","--local",str(repo),str(root)],check=True)
    subprocess.run(["git","-C",str(root),"checkout","--quiet","--detach",commit],check=True)
    env=dict(os.environ,CARGO_TARGET_DIR=str(work/"target"),CARGO_BUILD_JOBS="2",CARGO_PROFILE_DEV_DEBUG="0",CARGO_PROFILE_TEST_DEBUG="0",CARGO_INCREMENTAL="0")
    def test(target,case):
        return subprocess.run(["cargo","test","--locked","--offline","-p","cg-indexer","--test",target,case,"--","--exact"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=900)
    for _,_,_,_,target,case in MUTANTS:
        r=test(target,case)
        ok=r.returncode==0 and f"test {case} ... ok" in r.stdout
        result["baseline"][case]=ok
        if not ok: raise RuntimeError(f"baseline failed {case}: {r.stdout[-3500:]}")
    for key,file,old,new,target,case in MUTANTS:
        path=root/"crates/indexer/src"/file
        original=path.read_text()
        if original.count(old)!=1: raise RuntimeError(f"expected exactly one anchor for {key}")
        try:
            path.write_text(original.replace(old,new))
            r=test(target,case)
        finally:
            path.write_text(original)
        if r.returncode==0: status="survived"
        elif f"test {case} ... FAILED" in r.stdout: status="killed"
        else: status="invalid"
        at=r.stdout.find(f"thread '{case}'")
        result["mutants"].append({"id":key,"status":status,"test":f"{target}::{case}",
                    "failure":r.stdout[at:at+620].split("note:")[0].strip() if at>=0 else r.stdout[-620:]})
        output.write_text(json.dumps(result,indent=2)+"\n")
        print(key,status,flush=True)
    if any(m["status"]!="killed" for m in result["mutants"]):raise SystemExit(1)


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("repo",type=Path);p.add_argument("revision");p.add_argument("output",type=Path)
    p.add_argument("--scratch-parent",type=Path,help="Directory with about 1.5 GiB free; private temp is removed afterwards.")
    a=p.parse_args()
    with tempfile.TemporaryDirectory(prefix="codeweave-resolver-mutants-",dir=a.scratch_parent) as w:
        run(a.revision,a.repo,Path(w),a.output.resolve())
