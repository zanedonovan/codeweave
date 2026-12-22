#!/usr/bin/env python3
"""Exercise selected false-positive guards in an isolated renamed crate, reusing compiled dependencies."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

CASES = [
    ("accept-wrong-context-type", "gin.rs", "if !correct_type {", "if false {",
     "external_canonical_routes_group_prefix_terminal_handler_scope_and_unknown_mount"),
    ("ignore-local-method-ambiguity", "gin.rs", "if s.origin == Origin::Local && method.is_none() {", "if false {",
     "pinned_structural_registration_and_route_are_retracted_on_warm_source_change"),
    ("invent-dispatch-from-other-module", "gin.rs", "canonical.filter(|p| owner.is_some() && owner == module_root(mods, &p.0))", "canonical",
     "known_library_in_same_go_module_links_group_middleware_but_adjacent_module_does_not"),
]


def run(root, target):
    crate = root / "crates/indexer"
    env = dict(os.environ, CARGO_TARGET_DIR=str(target), CARGO_INCREMENTAL="0",
               CARGO_PROFILE_TEST_DEBUG="0",CARGO_PROFILE_DEV_DEBUG="0", CARGO_BUILD_JOBS="2")
    with tempfile.TemporaryDirectory() as work:
        w=Path(work)
        shutil.copytree(crate/"src", w/"src")
        shutil.copytree(crate/"tests/gin_fixture", w/"tests/gin_fixture")
        shutil.copyfile(crate/"tests/gin_chain.rs", w/"tests/gin_chain.rs")
        # No writes to the actual crates, and never overwrite their final artifacts.
        manifest=(crate/"Cargo.toml").read_text().replace('name = "cg-indexer"', 'name = "cg-indexer-gin-qa"')
        for dep in ("core","extract","kernel"):
            manifest=manifest.replace(f'path="../{dep}"',f'path={json.dumps(str(root/"crates"/dep))}')
        (w/"Cargo.toml").write_text(manifest+'\n[lib]\nname="cg_indexer"\n[workspace]\n')
        shutil.copyfile(root/"Cargo.lock",w/"Cargo.lock")
        subprocess.run(["cargo","metadata","--offline","--format-version=1"],env=env,cwd=w,stdout=subprocess.DEVNULL,check=True)
        def test(name):
            r=subprocess.run(["cargo","test","--locked","--offline","--test","gin_chain",name,"--","--exact"],
                             capture_output=True,text=True,env=env,cwd=w,timeout=600)
            return r.returncode,r.stdout+r.stderr
        out=[]
        for label,filename,old,new,name in CASES:
            p=w/"src"/filename
            original=p.read_text()
            assert original.count(old)==1,label
            code,log=test(name)
            assert code==0 and f"test {name} ... ok" in log, log[-2000:]
            p.write_text(original.replace(old,new))
            try:
                code,log=test(name)
            finally:
                p.write_text(original)
            assert code!=0 and f"test {name} ... FAILED" in log,log[-2000:]
            print(label,"killed",flush=True)
            out.append({"mutant":label,"case":name,"baseline":"passed","result":"killed"})
        return {"scope":"Three hand-selected behavior mutations; not exhaustive mutation coverage.",
                "source_sha256":{f:hashlib.sha256((crate/f).read_bytes()).hexdigest() for f in
                                 ("src/gin.rs","src/gin/syntax.rs","tests/gin_chain.rs")},"results":out}


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--root",type=Path,required=True)
    p.add_argument("--target",type=Path,required=True)
    p.add_argument("--output",type=Path,required=True)
    a=p.parse_args()
    a.output.write_text(json.dumps(run(a.root.resolve(),a.target.resolve()),indent=2)+"\n")
