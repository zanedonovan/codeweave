import unittest
from copy import deepcopy
from body_observations import bind, digest, verify_contract_digests
from pathlib import Path
from tempfile import TemporaryDirectory

class TestWholeBodies(unittest.TestCase):
    def setUp(self):
        self.body={"file":"graph.test.ts","title":"group gets callers","line":2,"expect_sites":1}
        self.expected={("graph.test.ts","group gets callers"):self.body}
        self.files={"__tests__/graph.test.ts":{"cases":[{"line":2,"title":"gets callers"}]}}
        self.report={"total":1,"native_passed":1,"reference_passed":1,"cases":[{**self.body,"reference":{"status":"passed"},"rust":{"status":"passed"}}]}

    def test_exact_and_failed(self):
        self.assertEqual(bind(deepcopy(self.files),self.report,self.expected,"graph"),{"passed":1})
        r=deepcopy(self.report);r["native_passed"]=0;r["cases"][0]["rust"]={"status":"failed","failure":"NATIVE_INDEX_REFUSED"}
        self.assertEqual(bind(self.files,r,self.expected,"graph"),{"failed":1})
        self.assertEqual(self.files["__tests__/graph.test.ts"]["cases"][0]["evidence"]["graph"]["failure"],"NATIVE_INDEX_REFUSED")

    def test_wrong_omitted_and_skipped(self):
        for fault in ("line","title","expect_sites","fewer","double","skip"):
            r=deepcopy(self.report)
            if fault=="fewer":r["cases"]=[]
            elif fault=="double":r["cases"]*=2
            elif fault=="skip":r["cases"][0]["rust"]["status"]="skipped"
            else:r["cases"][0][fault]="other"
            with self.subTest(fault=fault),self.assertRaises(ValueError):bind(deepcopy(self.files),r,self.expected,"graph")


class TestReceiptInputs(unittest.TestCase):
    def test_change_one_runner_lane_or_manifest_does_not_pass_for_a_known_binary(self):
        with TemporaryDirectory() as work:
            for field in ("runner_sha256","lane_sha256","manifest_sha256"):
                p=Path(work)/field;p.write_text("before")
                data={field:digest(p)}
                verify_contract_digests(data,{p:field})
                p.write_text("after")
                with self.subTest(field=field),self.assertRaises(ValueError):
                    verify_contract_digests(data,{p:field})
