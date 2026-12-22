"""Integrity checks for the independent source-site ledger using actual Linux receipt schema."""
import copy
import json
from pathlib import Path
import unittest
import navigation_cohorts as n

class NavigationCohorts(unittest.TestCase):
    def setUp(self):
        self.x=json.loads((n.VER/"reopen_bodies/observed-linux.json").read_bytes())
        self.m={"binary_sha256":self.x["binary_sha256"],"reopen_probe_sha256":self.x["reader_probe_sha256"]}
        self.sel={(r["file"],r["line"]):copy.deepcopy(r) for r in self.x["cases"]}
        self.src={"db-reopen-on-replace":self.x["source_sha256"]}
    def join(self):
        return n.join("reopen",self.x,self.m,self.sel,self.src)[0]
    def test_platform_count(self):
        self.assertEqual(self.join(),{"paired":5,"native_raw_pass":5,"platform_unexecuted":1})
        r=next(r for r in self.x["cases"] if r["gate"]=="windowsOnly")
        r["native"]={"status":"passed"}
        with self.assertRaisesRegex(ValueError,"unexecuted"):self.join()
    def test_stale_helper(self):
        self.m["reopen_probe_sha256"]=self.m["binary_sha256"]
        with self.assertRaisesRegex(ValueError,"wrong measured artifact"):self.join()
    def test_stale_adapter(self):
        self.x["harness_sha256"].pop("watch_storage/supervise.py")
        with self.assertRaisesRegex(ValueError,"stale adapter"):self.join()
    def test_mislabelled_case(self):
        self.x["cases"][0]["title"]=self.x["cases"][1]["title"]
        with self.assertRaisesRegex(ValueError,"wrong exact title"):self.join()
    def test_omitted_platform_gate(self):
        del self.x["cases"][3]
        with self.assertRaisesRegex(ValueError,"missing measured"):self.join()
if __name__=="__main__":unittest.main()
