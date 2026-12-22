#!/usr/bin/env python3
"""Independent real tests of four mutations to the release decision itself, not to the graph indexer."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE=Path(__file__).resolve().parent
CASES=(
    ("ignore_exact_endpoint","missing!=1 or canonical(obs.get(\"one_missing\"))!=canonical(forbidden[0])","missing!=1",
     "test_same_fixture_two_different_wrong_edges_cannot_share_count_or_first_witness"),
    ("ignore_public_cli","canonical(cli[\"cases\"]) == canonical(expected)","True",
     "test_semantically_unsafe_raw_improvement_or_missing_repaired_positive_fails"),
    ("ignore_static_controls","canonical(static[\"cases\"]) == canonical(reference)","True",
     "test_changed_reason_extra_positive_unknown_tag_or_silently_removed_control_fails"),
    ("allow_unrelated_gap",'"source_truth_pass":not failures','"source_truth_pass":True',
     "test_ordinary_missing_edges_and_skipped_indexes_remain_release_blocking"),
)


def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument("--out",type=Path,required=True)
    opt=parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        root=Path(work)
        for file in ("source_truth.py","test_source_truth.py","check_reference.py"):
            shutil.copyfile(HERE/file,root/file)
        for d in ("b9ab135","20be570"):
            (root/d).symlink_to(HERE/d,target_is_directory=True)
        guard=root/"source_truth.py";source=guard.read_text()
        results=[]
        for name,old,new,test in CASES:
            if source.count(old)!=1:
                raise ValueError(f"{name}: decision site not unique")
            case="test_source_truth.Adjudication."+test
            def run():
                return subprocess.run([sys.executable,"-B","-m","unittest",case],cwd=root,
                                      text=True,capture_output=True,timeout=60)
            if run().returncode:
                raise RuntimeError(f"{name}: unmutated test is not green")
            try:
                guard.write_text(source.replace(old,new));result=run()
            finally:
                guard.write_text(source)
            if result.returncode==0:state="survived"
            elif "FAIL: "+test+" " in result.stderr and "failures=1" in result.stderr:state="killed"
            else:state="invalid"
            results.append(dict(name=name,test=case,baseline="pass",state=state))
        opt.out.write_text(json.dumps({"scope":"Four preselected mutations of the verifier, not indexer runtime.",
            "verifier_sha256":hashlib.sha256(source.encode()).hexdigest(),"results":results},indent=2)+"\n")
        print("Source-truth gate mutations:",[(r["name"],r["state"]) for r in results])
        return int(any(r["state"]!="killed" for r in results))


if __name__=="__main__":
    raise SystemExit(main())
