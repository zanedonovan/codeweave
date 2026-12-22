#!/usr/bin/env python3
"""Three isolated first-party mutation checks for MCP tool authority & exact byte quotas."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

CASES = (
    ("tool_allowlist", "catalog.rs",
     "self.allowed.get(n).copied()", "NAMES.iter().copied().find(|raw| *raw == n)",
     "catalog::validation_tests::published_arguments_enforce_type_bounds_required_keys_and_enums"),
    ("receive_limit", "http.rs",
     "to_bytes(body, REQUEST_LIMIT)", "to_bytes(body, REQUEST_LIMIT + 1)",
     "http::stream_tests::stalled_body_cannot_monopolize_reads_and_drain_releases_capacity"),
    ("result_limit", "rpc.rs",
     "if chunk.len() > RESULT_LIMIT - self.0.len()", "if chunk.len() >= RESULT_LIMIT - self.0.len()",
     "rpc::tests::bytes_limit_is_inclusive_for_serialized_not_raw_text"),
)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("root", "target", "output"):
        parser.add_argument("--"+name, type=Path, required=True)
    opt = parser.parse_args()
    root = opt.root.resolve()
    target = opt.target.resolve()
    revision = subprocess.check_output(["git","rev-parse","HEAD"],cwd=root,text=True).strip()
    with tempfile.TemporaryDirectory(prefix="codeweave-mcp-mut-") as work:
        scratch = Path(work)
        cli = scratch / "crates/cli"
        shutil.copytree(root / "crates/cli", cli)
        for crate in (root/"crates").iterdir():
            if crate.name != "cli" and crate.is_dir():
                (scratch/"crates"/crate.name).symlink_to(crate, target_is_directory=True)
        for path in ("Cargo.toml", "Cargo.lock"):
            shutil.copyfile(root/path, scratch/path)
        for name in ("verification", "docs", "plugin"):
            (scratch/name).symlink_to(root/name, target_is_directory=True)
        sources = hashlib.sha256()
        for src in sorted(cli.rglob("*.rs")):
            sources.update(str(src.relative_to(cli)).encode()+b"\x00"+src.read_bytes())
        env = dict(os.environ,CARGO_TARGET_DIR=str(target),CARGO_INCREMENTAL="0")
        def run(test):
            cmd=["cargo","test","--locked","--offline","-p","spannercg","--lib",test,"--","--exact"]
            raw=subprocess.run(cmd,cwd=scratch,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=4200)
            if raw.returncode == 0 and "1 passed; 0 failed" in raw.stdout:
                return "passed", ""
            if raw.returncode and f"test {test} ... FAILED" in raw.stdout:
                return "killed", ""
            return "invalid", raw.stdout[-2000:]
        records=[]
        for name,file,old,new,test in CASES:
            path=cli/"src"/file
            before=path.read_text()
            if before.count(old)!=1:
                raise RuntimeError(f"source guard missing or duplicated: {name}")
            state,tail=run(test)
            if state!="passed":
                raise RuntimeError(f"unmodified test not green: {test}: {state} {tail}")
            try:
                path.write_text(before.replace(old,new))
                state,tail=run(test)
            finally:
                path.write_text(before)
            if state=="passed":state="survived"
            records.append(dict(name=name,test=test,baseline="passed",outcome=state))
            if tail: records[-1]["error"]=tail
        opt.output.write_text(json.dumps(dict(revision=revision,cli_rs_sha256=sources.hexdigest(),scope="Three intentional mutations. Native Rust unit tests, real SDK handler + Axum where applicable. Independent workspace mutation suite is separate.",results=records),indent=2)+"\n")
        print(json.dumps(records))
        raise SystemExit(any(r["outcome"]!="killed" for r in records))
if __name__=="__main__":main()
