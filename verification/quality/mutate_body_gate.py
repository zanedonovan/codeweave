"""Failing real unit-test runs on temporary copies of the release/verifier module, not Rust product mutations."""
import argparse,hashlib,json,re,shutil,subprocess,sys,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
CASES=(
 ("bind_actual_archive_member","whole_body.py",'inner==digest(cli)','True','Complete.test_archive_must_contain_same_bytes_not_merely_a_valid_executable'),
 ("preserve_raw_failure_source_line","body_controls.py",'frame=={"file":"resolution.test.ts","line":p["failure_line"],"column":p["column"]}','True','Individual.test_wrong_actual_assertion_diagnostic_or_index_refusal_never_qualifies'),
 ("require_corrected_original_assertions","body_controls.py",'if r["corrected_body"]!={"status":"passed"}:','if False:','Individual.test_all_independent_decoy_public_and_corrected_body_mandatory'),
 ("enforce_correct_compiler_on_pass","body_controls.py",'and c["kind"] in (("go",) if p["file"]=="main.go" else ("roslyn","mono"))','and True','Individual.test_swapping_compiler_kind_or_successful_artifact_cannot_qualify'),
 ("accept_observed_go_invalid_exit_two","body_controls.py",'c["exit"] in (1,2)','c["exit"]==1','Individual.test_go_invalid_exit_compatibility_requires_exact_independent_controls'),
 ("reject_other_go_invalid_exits","body_controls.py",'c["exit"] in (1,2)','c["exit"]!=0','Individual.test_go_invalid_exit_compatibility_requires_exact_independent_controls'),
 ("require_same_four_scala_compiler_results","body_dialect.py",'if p["compiler"]!=read(old):','if False:','Dialect.test_compiler_identity_and_raw_origin_cannot_be_substituted'),
 ("require_warm_graph_and_two_public_directions","body_dialect.py",'and r["links"]==expected','and True','Dialect.test_warm_withdrawal_edition_provenance_and_both_public_directions_required'),
 ("require_both_scala_corrected_bodies","body_dialect.py",'if p["corrected_bodies"]!={"scala3":{"status":"passed"},"case-class-scala2":{"status":"passed"}}:','if False:','Dialect.test_warm_withdrawal_edition_provenance_and_both_public_directions_required'))
def main():
    q=argparse.ArgumentParser(description=__doc__);q.add_argument("--out",type=Path,required=True);a=q.parse_args();rows=[]
    with tempfile.TemporaryDirectory() as work:
        root=Path(work)/'verification';wd=root/'quality';wd.mkdir(parents=True)
        for f in ('whole_body.py','body_controls.py','check_reference.py','test_whole_body.py','body_dialect.py','test_body_dialect.py'):shutil.copyfile(HERE/f,wd/f)
        for f in ('8407636','body-gate'):(wd/f).symlink_to(HERE/f,target_is_directory=True)
        for d in ('resolution_bodies','extraction_bodies','portable_bodies','extended_bodies','scala_php_factory'):(root/d).symlink_to(HERE.parent/d,target_is_directory=True)
        for name,f,old,new,method in CASES:
            p=wd/f;src=p.read_text()
            if src.count(old)!=1:raise RuntimeError('missing or duplicate mutation site: '+name)
            module='test_body_dialect' if f=='body_dialect.py' else 'test_whole_body'
            args=[sys.executable,'-B','-m','unittest',module+'.'+method]
            run=lambda:subprocess.run(args,cwd=wd,timeout=60,capture_output=True,text=True)
            if run().returncode:raise RuntimeError('baseline failed: '+name)
            try:p.write_text(src.replace(old,new));changed=run()
            finally:p.write_text(src)
            status='survived' if changed.returncode==0 else 'killed' if 'FAIL: '+method.split('.')[1]+' ' in changed.stderr and re.search(r'FAILED \(failures=[1-9]\d*\)',changed.stderr) else 'unviable'
            rows.append(dict(name=name,test=method,source_sha256=hashlib.sha256(src.encode()).hexdigest(),baseline='pass',status=status))
    a.out.write_text(json.dumps(rows,indent=2)+'\n');print({r['name']:r['status'] for r in rows});return int(any(x['status']!='killed' for x in rows))
if __name__=="__main__":raise SystemExit(main())
