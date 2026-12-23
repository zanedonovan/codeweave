import unittest
from compare_branch_spans import spans

class Spans(unittest.TestCase):
    def test_duplicates_do_not_count_new_branches_or_merge_distinct_decisions(self):
        def go(branches,total,hit):
            return spans(dict(branches=branches,summary={'branches':{'count':total,'covered':hit}}),dict(total=total,hit=hit))
        self.assertEqual(go([[1,2,1,7,1,0],[1,2,1,7,0,1]],2,2),{(1,2,1,7,0):True,(1,2,1,7,1):True})
        self.assertIsNone(go([[1,2,1,7,1,0],[1,2,1,7,0,1]],4,2))
        with self.assertRaises(ValueError):spans({'branches':[], 'summary':{'branches':{'count':2,'covered':1}}},dict(total=3,hit=1))
