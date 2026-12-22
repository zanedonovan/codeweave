"""Contract tests; counterfactual green controls deliberately do not assert current candidate parity."""
from copy import deepcopy
import json
from pathlib import Path
import unittest

from source_truth import HERE, SETS, PIN, SYNTHESIS, TESTS, evaluate, reviewed_controls


class Adjudication(unittest.TestCase):
    def setUp(self):
        def read(d,n):return json.loads((HERE/d/n).read_text())
        self.historical={n:read("b9ab135",n) for n in SETS}
        self.inputs={n:read("20be570",n) for n in SETS}
        self.static=read("20be570","adjudicated.json")
        self.sha=self.static["binary_sha256"]
        self.cli=dict(reference=PIN,binary_sha256=self.sha,cases=[
            dict(case=r["case"],input_sha256=r["input_sha256"],answers=[
                dict(pair=c["pair"],present=c["truth"]=="supported") for c in r["controls"]
            ]) for r in reviewed_controls()])
        # A hypothetical candidate with every still-open unrelated relationship repaired.
        for n,r in self.inputs.items():
            for case in r["cases"]:
                case["rust" if n==SYNTHESIS else "port"]="indexed"
                if n==SYNTHESIS and any(k in TESTS and o["one_missing"] for k,o in case["observed"].items()): continue
                observations=list(case["observed"].values()) if n==SYNTHESIS else [case[k] for k in SETS[n][1]]
                for o in observations:
                    o["found_in_rust" if n==SYNTHESIS else "exact"]=o["reference"]
                    o["one_missing" if n==SYNTHESIS else "example_not_found"]=None
    def run_gate(self):
        return evaluate(self.inputs,self.historical,self.static,self.cli,self.sha)
    def marked(self,k="mediatr-dispatch"):
        return next(r for r in self.inputs[SYNTHESIS]["cases"] if r["test"]==TESTS[k])
    def test_allowed_cases_are_three_omissions_not_a_false_raw_pass(self):
        r=self.run_gate()
        self.assertTrue(r["source_truth_pass"])
        self.assertFalse(r["raw_inclusion_pass"])
        self.assertEqual(len(r["reviewed_source_omissions"]),3)
    def test_literal_raw_success_is_not_overridden_by_failed_source_decision(self):
        for label in TESTS:
            o=self.marked(label)["observed"][label]
            o["found_in_rust"]=o["reference"];o["one_missing"]=None
        r=self.run_gate()
        self.assertTrue(r["raw_inclusion_pass"]);self.assertFalse(r["source_truth_pass"])
    def test_same_fixture_two_different_wrong_edges_cannot_share_count_or_first_witness(self):
        row=self.marked()["observed"]["mediatr-dispatch"]
        row["found_in_rust"]-=1
        self.assertFalse(self.run_gate()["source_truth_pass"])
        row["found_in_rust"]+=1
        row["one_missing"][2][3]+=1  # same file/name, wrong exact declaration
        self.assertFalse(self.run_gate()["source_truth_pass"])
    def test_changed_source_scope_status_and_digest_never_pass(self):
        for mutation in (
            lambda x:x.marked()["files"].update({"extra":"e"*64}),
            lambda x:x.marked().update(test="wrong test"),
            lambda x:x.inputs[SYNTHESIS].update(binary_sha256="b"*64),
            lambda x:x.cli.update(binary_sha256="c"*64),
            lambda x:x.static.update(reference="new pin"),
            lambda x:x.inputs.pop("native-and-app.json"),
        ):
            self.setUp();mutation(self)
            with self.assertRaises(ValueError):self.run_gate()
    def test_semantically_unsafe_raw_improvement_or_missing_repaired_positive_fails(self):
        for part, field in (("static","controls"),("cli","answers")):
            for idx in (0,1,2,3,4,5):
                self.setUp();case=getattr(self,part)["cases"][idx]
                key="port_emits" if part=="static" else "present"
                entry=next((x for x in case[field] if not x[key]),case[field][-1])
                entry[key]=not entry[key]
                with self.assertRaises(ValueError):self.run_gate()
    def test_changed_reason_extra_positive_unknown_tag_or_silently_removed_control_fails(self):
        for edit in (lambda r:r.update(reason="ignore"),lambda r:r["controls"].pop(),
                     lambda r:r["controls"].append(deepcopy(r["controls"][0])),
                     lambda r:r.update(port_tagged_pairs_outside_controls=["new"]),
                     lambda r:r["controls"][0].update(reference_emits=1)):
            self.setUp();edit(self.static["cases"][0])
            with self.assertRaises(ValueError):self.run_gate()
    def test_ordinary_missing_edges_and_skipped_indexes_remain_release_blocking(self):
        r=next(r for r in self.inputs["native-and-app.json"]["cases"] if r["cross_file"]["exact"]>0)
        r["cross_file"]["exact"]-=1
        self.assertFalse(self.run_gate()["source_truth_pass"])
        self.setUp();self.marked().update(rust="failed")
        with self.assertRaises(ValueError):self.run_gate()
    def test_unrelated_current_differences_not_waived_by_three_decisions(self):
        for n in SETS:self.inputs[n]=json.loads((HERE/"20be570"/n).read_text())
        r=self.run_gate();self.assertEqual(len(r["reviewed_source_omissions"]),3)
        self.assertFalse(r["source_truth_pass"]);self.assertGreater(len(r["other_failures"]),0)


if __name__=="__main__":unittest.main()
