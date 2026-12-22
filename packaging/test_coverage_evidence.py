import importlib.util
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

ENTRY = Path(__file__).with_name("coverage_evidence.py")
spec = importlib.util.spec_from_file_location("evidence", ENTRY)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
SHA = "1" * 40


def report():
    counts = {"lines":{"total":10001,"hit":10001}, "branches":{"total":19999,"hit":19999}}
    tracked = subprocess.check_output(["git","-C",ENTRY.parents[1],"ls-files","-z","--","crates"],text=True).split("\0")
    return {"commit":SHA,"not_in_export":[],
            "per_file":{p:counts for p in tracked if p.endswith(".rs")},
            "groups":{"first_party_rust":counts.copy(),"upstream_derived_kernel":counts.copy()},
            "strict_first_party_without_separate_test_modules":counts.copy()}


class Evidence(unittest.TestCase):
    def run_gate(self, data, expected=SHA):
        with tempfile.TemporaryDirectory() as work:
            path=Path(work)/"coverage.json";path.write_text(json.dumps(data))
            return subprocess.run(["python3", ENTRY, path, "--revision",expected],
                                  capture_output=True, text=True)
    def test_exact_evidence_can_pass_and_one_missed_outcome_fails(self):
        data=report();self.assertEqual(self.run_gate(data).returncode,0)
        data["groups"]["first_party_rust"]["lines"]={"total":10001,"hit":10000}
        r=self.run_gate(data);self.assertNotEqual(r.returncode,0);self.assertIn("1 uncovered",r.stdout)
    def test_omissions_have_no_implicit_declaration_or_generated_file_exception(self):
        for path in ["crates/tester/build.rs","crates/something/src/lib.rs"]:
            data=report();data["not_in_export"].append(path)
            with self.assertRaisesRegex(ValueError,"without counters"):module.verify(data,SHA)
    def test_omitted_executable_source_silently_removed_from_the_manifest_fails(self):
        data=report();data["per_file"].pop("crates/cli/src/rpc.rs")
        with self.assertRaisesRegex(ValueError,"inventory differs"):module.verify_inventory(data)
    def test_declaration_only_body_must_be_identical_to_reviewed_bytes(self):
        rel="crates/core/src/model.rs";data=report();data["per_file"].pop(rel);data["not_in_export"]=[rel]
        with tempfile.TemporaryDirectory() as work:
            root=Path(work)
            with self.assertRaisesRegex(ValueError,"without counters"):module.verify(data,SHA,root)
            entry=root/rel;entry.parent.mkdir(parents=True)
            # Exercise the actual reviewed digest on its frozen fixture. Production
            # model evolution is not permission to extend the coverage exception.
            entry.write_bytes((ENTRY.parent/"fixtures/model-declarations-v1.rs.txt").read_bytes())
            module.verify(data,SHA,root)
            entry.write_text("fn logic() { panic!() }")
            with self.assertRaisesRegex(ValueError,"without counters"):module.verify(data,SHA,root)
    def test_stale_missing_or_absent_input_never_passes(self):
        with self.assertRaises(ValueError):module.verify(report(), "2"*40)
        for key in ["commit","not_in_export","per_file","groups","strict_first_party_without_separate_test_modules"]:
            data=report();del data[key]
            self.assertNotEqual(self.run_gate(data).returncode,0,key)
    def test_actual_incomplete_workspace_snapshot_cannot_promote(self):
        root=ENTRY.parents[1]
        path=root/"verification/quality/b9ab135/coverage-workspace-and-external.json"
        data=json.loads(path.read_text())
        self.assertNotEqual(self.run_gate(data,data["commit"]).returncode,0)

if __name__=="__main__":unittest.main()
