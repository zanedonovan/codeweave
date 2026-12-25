#!/usr/bin/env python3
"""Real, isolated Rust mutations of the exact checkout authority module, not a full CLI mutation run."""
import argparse,hashlib,json,os,shutil,subprocess,tempfile,tomllib
from pathlib import Path
from candidate_contracts import authority_inputs
ROOT=Path(__file__).resolve().parents[2]
CHECKOUT=Path("crates/cli/src/compat/checkout.rs")
ROOT_GUARD=Path("crates/cli/src/root_guard.rs")
IDENTITY=Path("crates/indexer/src/checkout_identity.rs")
TEST=Path("verification/quality/checkout/authority.rs")
def sha(data): return hashlib.sha256(data).hexdigest()
MUTANTS=(
    ("same_file_bytes",CHECKOUT,'if format!("{:x}", Sha256::digest(&data)) != expected {',"if false {","changed_bytes_are_rejected_after_open"),
    ("no_symlink_component",CHECKOUT,"OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK","OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK","link_to_matching_bytes_is_not_a_file_entitlement"),
    ("directory_identity",IDENTITY,"h.update(m.ino().to_be_bytes());","h.update(0u64.to_be_bytes());","replacement_is_a_different_checkout"))
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--out",type=Path,required=True);a=p.parse_args()
    packages=tomllib.loads((ROOT/"Cargo.lock").read_text())["package"]
    verts={k:next(row["version"] for row in packages if row["name"]==k and (k!="sha2" or row["version"].startswith("0.10."))) for k in ("anyhow","tempfile","rustix","sha2")}
    inputs=authority_inputs(ROOT)
    evidence={"scope":"Exact production checkout.rs, root_guard.rs and checkout_identity.rs compiled in an isolated small crate; actual public/internal identity wiring also hashed. Tests target filesystem guards; separate evidence exercises both full binaries and actual MCP.","inputs":inputs,"dependencies":verts,"results":[]}
    with tempfile.TemporaryDirectory(prefix="codeweave-authority-mut-") as w:
        tmp=Path(w);src=tmp/"src";src.mkdir()
        (tmp/"Cargo.toml").write_text('[package]\nname="codeweave-checkout-authority-qa"\nversion="0.0.0"\nedition="2021"\n[dependencies]\n'+''.join(f'{k}={{version="={v}"'+(',features=["fs"]' if k=="rustix" else '')+'}\n' for k,v in verts.items()))
        # The crate-name alias is only wiring: Checkout's cg_indexer call runs
        # the complete actual production module copied below, not a stand-in.
        (src/"lib.rs").write_text("extern crate self as cg_indexer;\nmod checkout_identity;\npub use checkout_identity::checkout_identity;\nmod root_guard;\nuse root_guard::safe_root;\nmod checkout;\n#[cfg(test)] mod authority;\n")
        staged={CHECKOUT:src/"checkout.rs",ROOT_GUARD:src/"root_guard.rs",IDENTITY:src/"checkout_identity.rs",TEST:src/"authority.rs"}
        for path,target in staged.items():shutil.copyfile(ROOT/path,target)
        def staged_matches():
            return all(sha(target.read_bytes()) == inputs[str(path)] for path,target in staged.items())
        if not staged_matches():
            raise ValueError("isolated authority inputs differ from current exact source")
        env=dict(os.environ,CARGO_TARGET_DIR=str(tmp/"target"),CARGO_INCREMENTAL="0")
        subprocess.run(["cargo","generate-lockfile","--offline"],cwd=tmp,env=env,check=True)
        for name,path,old,new,test in MUTANTS:
            target=staged[path]
            origin_bytes=target.read_bytes();origin=origin_bytes.decode("utf-8")
            if origin.count(old)!=1: raise ValueError(f"{name}: production guard changed")
            def run():
                c=subprocess.run(["cargo","test","--locked","--offline",f"authority::{test}","--","--exact"],env=env,cwd=tmp,capture_output=True,text=True,timeout=420)
                if c.returncode==0 and "1 passed; 0 failed" in c.stdout: return "passed"
                if c.returncode and f"test authority::{test} ... FAILED" in c.stdout: return "killed"
                raise RuntimeError(f"unviable baseline or mutant: {test}: {(c.stderr+c.stdout)[-1400:]}")
            if run()!="passed": raise ValueError(f"{name}: baseline failed")
            try:
                target.write_bytes(origin.replace(old,new).encode("utf-8"));result=run()
            finally:target.write_bytes(origin_bytes)
            evidence["results"].append({"name":name,"test":test,"unmodified":"passed","outcome":"survived" if result=="passed" else result})
        if not staged_matches() or authority_inputs(ROOT) != inputs:
            raise ValueError("authority input bytes changed during isolated mutation checks")
    a.out.write_text(json.dumps(evidence,indent=2)+"\n")
    print(json.dumps(evidence["results"]))
    return int(any(r["outcome"]!="killed" for r in evidence["results"]))
if __name__=="__main__":raise SystemExit(main())
