"""Integrity checks for the evidence inventory, not additional subject-program cases."""
import unittest
from copy import deepcopy
from behavior_inventory import PIN, mark_extraction


class NativeBodyInventory(unittest.TestCase):
    def setUp(self):
        self.body = {"title":"Native one", "file":"x.test.ts","line":2,"expect_sites":1}
        self.selected = {("x.test.ts","Native one"):self.body}
        self.files = {"__tests__/x.test.ts":{"source_sha256":"src","cases":[{"title":"one","line":2}]}}
        self.report = {"upstream":PIN,"probe_sha256":"exe","adapter_sha256":"a","probe_source_sha256":"h",
                       "test_sha256":{"x":"src"},"total":1,"native_passed":1,"reference_passed":1,
                       "cases":[dict(self.body,reference={"status":"passed"},rust={"status":"passed"})]}

    def run_report(self,r):
        return mark_extraction(r,deepcopy(self.files),{"extraction_probe_sha256":"exe"},self.selected,"a","h")

    def test_outcome_and_provenance(self):
        self.assertEqual(self.run_report(self.report),{"passed":1})
        r=deepcopy(self.report);r["native_passed"]=0;r["cases"][0]["rust"]["status"]="failed"
        self.assertEqual(self.run_report(r),{"failed":1})
        for field in ("upstream","probe_sha256","adapter_sha256","probe_source_sha256","test_sha256","total","native_passed"):
            with self.subTest(field=field),self.assertRaises(ValueError):
                self.run_report({**self.report,field:None})

    def test_entire_manifest_line_and_title(self):
        for fault in ("line","title","expect_sites","fewer","dupe"):
            r=deepcopy(self.report)
            if fault=="fewer":r["cases"]=[]
            elif fault=="dupe":r["cases"]*=2
            else:r["cases"][0][fault]="wrong"
            with self.subTest(fault=fault),self.assertRaises(ValueError):self.run_report(r)
