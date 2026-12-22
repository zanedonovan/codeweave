#!/usr/bin/env python3
"""Compile the native policy source and its real unit tests in isolation. No Cargo target reuse."""
import argparse,hashlib,json,shutil,subprocess,tempfile
from pathlib import Path
SOURCE=Path(__file__).resolve().parents[2]/"crates/cli/src/watch_policy.rs"
CASES=[("disable_before_force","if disabled {","if disabled && !force {","explicit_disable_precedes_force_and_force_only_overrides_mount_detection"),
       ("single_letter_mount","s.len() == 1","!s.is_empty()","restricts_only_single_ascii_drive_components_on_wsl")]
def run():
    code=SOURCE.read_text();rustc=shutil.which("rustc")
    if not rustc:raise ValueError("rustc missing")
    result={"compiler":subprocess.check_output([rustc,"--version"],text=True).strip(),
            "policy_sha256":hashlib.sha256(code.encode()).hexdigest(),"mutations":[]}
    with tempfile.TemporaryDirectory() as work:
        d=Path(work)
        for name,old,new,expected in [("unmodified",None,None,None),*CASES]:
            if old and code.count(old)!=1:raise ValueError("mutation site not unique")
            src=d/(name+".rs");src.write_text(code.replace(old,new) if old else code)
            exe=d/name
            subprocess.run([rustc,"--edition=2021","--test",src,"-o",exe],check=True,capture_output=True,timeout=30)
            p=subprocess.run([exe],text=True,capture_output=True,timeout=10)
            if expected is None:
                if p.returncode!=0 or "2 passed; 0 failed" not in p.stdout:raise ValueError("baseline not clean")
                result["baseline_tests_passed"]=2
            else:
                if p.returncode!=101 or f"test tests::{expected} ... FAILED" not in p.stdout or "1 passed; 1 failed" not in p.stdout:
                    raise ValueError(f"{name} was not killed by designated assertion")
                result["mutations"].append({"mutation":name,"old":old,"new":new,"killed_by":expected})
    return result
if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--out",type=Path,required=True);a=p.parse_args()
    a.out.write_text(json.dumps(run(),indent=2)+"\n")
