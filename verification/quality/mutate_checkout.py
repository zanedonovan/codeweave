#!/usr/bin/env python3
"""Real, isolated Rust mutations of the exact checkout authority module, not a full CLI mutation run."""
import argparse,hashlib,json,os,shutil,subprocess,tempfile,tomllib
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
CHECKOUT=Path("crates/cli/src/compat/checkout.rs")
TEST=Path("verification/quality/checkout/authority.rs")
def sha(data): return hashlib.sha256(data).hexdigest()
MUTANTS=(
    ("same_file_bytes","format!(\"{:x}\", Sha256::digest(&data)) == expected","!expected.is_empty()","changed_bytes_are_rejected_after_open"),
    ("no_symlink_component","OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK","OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK","link_to_matching_bytes_is_not_a_file_entitlement"),
    ("directory_identity","h.update(m.ino().to_be_bytes());","h.update(0u64.to_be_bytes());","replacement_is_a_different_checkout"))
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--out",type=Path,required=True);a=p.parse_args()
    packages=tomllib.loads((ROOT/"Cargo.lock").read_text())["package"]
    verts={k:next(row["version"] for row in packages if row["name"]==k and (k!="sha2" or row["version"].startswith("0.10."))) for k in ("anyhow","tempfile","rustix","sha2")}
    origin=(ROOT/CHECKOUT).read_text()
    cli=(ROOT/"crates/cli/src/lib.rs").read_text()
    pre=cli.index("fn safe_root(root: &Path) -> Result<PathBuf> {");post=cli.index("\n}",pre)+2
    safe_root=cli[pre:post]
    evidence={"scope":"Exact production checkout.rs and safe_root compiled in an isolated small crate. Tests target filesystem guards; separate evidence exercises both full binaries and actual MCP.","inputs":{str(CHECKOUT):sha(origin.encode()),str(TEST):sha((ROOT/TEST).read_bytes()),"crates/cli/src/lib.rs:safe_root":sha(safe_root.encode())},"dependencies":verts,"results":[]}
    with tempfile.TemporaryDirectory(prefix="codeweave-authority-mut-") as w:
        tmp=Path(w);src=tmp/"src";src.mkdir()
        (tmp/"Cargo.toml").write_text('[package]\nname="codeweave-checkout-authority-qa"\nversion="0.0.0"\nedition="2021"\n[dependencies]\n'+''.join(f'{k}={{version="={v}"'+(',features=["fs"]' if k=="rustix" else '')+'}\n' for k,v in verts.items()))
        target=src/"checkout.rs"
        (src/"lib.rs").write_text("use anyhow::{ensure,Context,Result};\nuse std::{fs,path::{Path,PathBuf}};\n"+safe_root+"\nmod checkout;\n#[cfg(test)] mod authority;\n")
        shutil.copyfile(ROOT/TEST,src/"authority.rs");target.write_text(origin)
        env=dict(os.environ,CARGO_TARGET_DIR=str(tmp/"target"),CARGO_INCREMENTAL="0")
        subprocess.run(["cargo","generate-lockfile","--offline"],cwd=tmp,env=env,check=True)
        for name,old,new,test in MUTANTS:
            if origin.count(old)!=1: raise ValueError(f"{name}: production guard changed")
            def run():
                c=subprocess.run(["cargo","test","--locked","--offline",f"authority::{test}","--","--exact"],env=env,cwd=tmp,capture_output=True,text=True,timeout=420)
                if c.returncode==0 and "1 passed; 0 failed" in c.stdout: return "passed"
                if c.returncode and f"test authority::{test} ... FAILED" in c.stdout: return "killed"
                raise RuntimeError(f"unviable baseline or mutant: {test}: {(c.stderr+c.stdout)[-1400:]}")
            if run()!="passed": raise ValueError(f"{name}: baseline failed")
            try:
                target.write_text(origin.replace(old,new));result=run()
            finally:target.write_text(origin)
            evidence["results"].append({"name":name,"test":test,"unmodified":"passed","outcome":"survived" if result=="passed" else result})
    a.out.write_text(json.dumps(evidence,indent=2)+"\n")
    print(json.dumps(evidence["results"]))
    return int(any(r["outcome"]!="killed" for r in evidence["results"]))
if __name__=="__main__":raise SystemExit(main())
