import unittest
from phase29_cohorts import new_rows, repeat_rows

class CohortTest(unittest.TestCase):
    def setUp(self):
        self.base=dict(file="queue.test.ts",line=1,title="x",expect_sites=1,condition=None,
                       parameter_id=None,parameter_origin=None)
        self.sel={(self.base["file"],self.base["line"],self.base["title"]):self.base}
        self.row={**self.base,"reference":{"status":"passed","asserted":True,"observed_assertion_calls":1},
                  "rust":None,"native_scope":"unsupported original-only worker API"}
    def test_reference_only_never_pairs_or_reports_unasserted_success(self):
        counts,_=new_rows("queue",[self.row],self.sel)
        self.assertEqual(counts["reference_only"],1)
        for r in [
            {**self.row,"rust":{"status":"passed"}},
            {**self.row,"reference":{"status":"passed","asserted":False,"observed_assertion_calls":1}},
            {**self.row,"condition":"posix"},
        ]:
            with self.assertRaises(ValueError):new_rows("queue",[r],self.sel)
    def test_unavailable_is_not_asserted(self):
        row={**self.row,"reference":None,"not_attempted":"actual host control unavailable"}
        c,_=new_rows("bind",[row],self.sel,unavailable=True)
        self.assertEqual(c,{"unavailable_original":1})
        with self.assertRaises(ValueError):
            new_rows("bind",[self.row],self.sel,unavailable=True)
    def test_repeat_identity_no_double_count(self):
        row={**self.base,"reference":{"status":"passed"},"rust":{"status":"failed","failure":"actual assertion"}}
        current={**row,"rust":{"status":"passed"}}
        counts,_=repeat_rows({"cases":[current]},{"cases":[row]},self.sel,"receiver")
        self.assertEqual(counts["gains"],1)
        with self.assertRaises(ValueError):
            repeat_rows({"cases":[current,current]},{"cases":[row]},self.sel,"receiver")

if __name__=="__main__":unittest.main()
