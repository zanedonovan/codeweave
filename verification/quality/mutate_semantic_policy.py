#!/usr/bin/env python3
"""Real isolated mutations of the verifier. These are not mutations of the indexing engine."""
import argparse,hashlib,json,re,shutil,subprocess,sys,tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parent
CASES=(
    ("require_literal_endpoints","semantic_policy.py",'actual["endpoints_present"] is True','True',"test_public_repair_and_literal_endpoints_are_mandatory"),
    ("require_public_navigation","semantic_policy.py",'actual["public"] is control["present"]','True',"test_public_repair_and_literal_endpoints_are_mandatory"),
    ("compare_missing_sample","source_truth.py","canonical(fresh)==canonical(obs)","fresh['reference']==obs['reference'] and fresh['exact']==obs['exact']","test_raw_sample_swap_at_fixed_count_fails"),
    ("preserve_unreviewed_miss","source_truth.py","missing_pairs-admitted","missing_pairs-missing_pairs","test_ordinary_new_miss_is_not_consumed_with_a_reviewed_pair"))
NAV_CASES=(
    ("check_public_typed_walk","semantic_navigation.py",'key(a["walks"])==key(dict.fromkeys(c["via"],positive))','True',"test_callbacks_and_render_kinds_must_be_public_and_have_exact_tag"),
    ("preserve_noncallable_site_owner","semantic_navigation.py",'a["owners"]==[s["owner"]]','True',"test_missing_method_requires_exact_public_noncallable_site_owner_and_source"),
    ("do_not_auto_truncate_source_range","semantic_navigation.py",'0<=l<r<=len(raw)//2','0<=l<r',"test_utf16_quotes_and_out_of_range_offsets"),
    ("reject_overlapping_domains","source_truth.py",'not (domains.keys() & newest.keys())','True',"test_unknown_coverage_cannot_be_overwritten"))
def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument("--out",type=Path,required=True);parser.add_argument("--navigation",action="store_true");a=parser.parse_args()
    res=[]
    with tempfile.TemporaryDirectory() as d:
        wd=Path(d)
        for f in ("semantic_policy.py","source_truth.py","test_semantic_policy.py","check_reference.py"):shutil.copyfile(ROOT/f,wd/f)
        if a.navigation:
            for f in ("semantic_navigation.py","test_semantic_navigation.py"):shutil.copyfile(ROOT/f,wd/f)
        for d in ("semantic","b9ab135","20be570","e75ebbb","1d543ae"):(wd/d).symlink_to(ROOT/d,target_is_directory=True)
        for name,f,old,new,method in (NAV_CASES if a.navigation else CASES):
            p=wd/f;s=p.read_text()
            if s.count(old)!=1:raise RuntimeError(f"{name}: guard no longer unique")
            def run():
                return subprocess.run([sys.executable,"-B","-m","unittest",("test_semantic_navigation.Navigation." if a.navigation else "test_semantic_policy.ExactPairs.")+method],cwd=wd,timeout=60,capture_output=True,text=True)
            if run().returncode:raise RuntimeError(f"{name}: baseline failed")
            try:p.write_text(s.replace(old,new));actual=run()
            finally:p.write_text(s)
            status=("survived" if not actual.returncode else "killed" if "FAIL: "+method+" " in actual.stderr and bool(re.search(r"FAILED \(failures=[1-9]\d*\)",actual.stderr)) else "unviable")
            res.append(dict(name=name,test=method,source_sha256=hashlib.sha256(s.encode()).hexdigest(),baseline="pass",status=status))
    a.out.write_text(json.dumps(res,indent=2)+"\n");print([(x['name'],x['status']) for x in res]);return int(any(x['status']!='killed' for x in res))
if __name__=="__main__":raise SystemExit(main())
