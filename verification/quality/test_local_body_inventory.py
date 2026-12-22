import copy
import unittest
from local_body_inventory import attach, dispositions, bind_transport

class LocalAttribution(unittest.TestCase):
    def setUp(self):
        self.row={"title":"same", "line":12}
        self.files={"__tests__/demo.test.ts":{"cases":[self.row]}}
        self.base={"file":"demo.test.ts","title":"group same","line":12,"expect_sites":1}
        self.expected={("demo.test.ts","group same"):self.base}
        self.case={**self.base,"reference":{"status":"passed"},"rust":{"status":"failed","failure":"operation refused"}}

    def test_partial_runtime_is_not_counted_as_a_pass(self):
        counts=attach("sync",self.files,{"cases":[self.case]},self.expected)
        self.assertEqual((counts["paired"],counts["failed"],counts["passed"]),(1,1,0))
        self.assertEqual(len(self.row["evidence"]["unchanged_local_sync"]),1)

    def test_equal_counts_cannot_replace_declarations(self):
        for key,val in (("title","other same"), ("line",13), ("expect_sites",2)):
            with self.subTest(key=key),self.assertRaises(ValueError):
                attach("sync",copy.deepcopy(self.files),{"cases":[{**self.case,key:val}]},self.expected)
        with self.assertRaises(ValueError):
            attach("sync",self.files,{"cases":[self.case,self.case]},self.expected)

    def test_native_missing_and_original_infrastructure_failure_are_not_measurements(self):
        with self.assertRaises(ValueError): dispositions({"reference":{"status":"passed"},"rust":None})
        with self.assertRaises(ValueError): dispositions({**self.case,"reference":{"status":"failed","failure":"Vitest worker crashed"}})
        with self.assertRaises(ValueError): bind_transport("install",{"runner_sha256":"wrong"})

if __name__=="__main__":unittest.main()
