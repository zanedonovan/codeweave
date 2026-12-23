import copy
import unittest
from phase20_cohorts import EXPECT, SITES, observe, ident

class Phase20(unittest.TestCase):
    def test_domain_is_disjoint(self):
        sites=[(s,i) for fs in SITES.values() for s,ls in fs.items() for i in ls]
        self.assertEqual(len(set(sites)),len(sites));self.assertEqual(len(sites),120)
        self.assertEqual(sum(EXPECT.values()),220);self.assertNotIn(('scip-adapter',275),sites)
    def test_runtime_assertions_and_retention(self):
        site=dict(file='explore-nl-stopword-collision.test.ts',line=109,title='Natural-language ranking',expect_sites=2,condition=None,parameter_origin=None)
        a={'status':'passed','observed_assertion_calls':1,'asserted':True};b={'status':'failed','failure':'AssertionError: expected header','observed_assertion_calls':1,'asserted':True}
        row=dict(**site,reference=a,default=b,retained=a);sel={ident(site):site}
        counts,got=observe('search',[row],sel);self.assertEqual((counts['native_raw_pass'],counts['alternate_retained_pass']),(0,1))
        self.assertEqual(got[0]['native'],b)
        for edits in ([dict(row,default={**a,'observed_assertion_calls':0,'asserted':False})],[row,row],[dict(row,line=117)],[dict(row,platform_skipped=True)],[dict(row,retained={**b,'status':'pending'})],[]):
            with self.assertRaises((ValueError,RuntimeError)):observe('search',edits,sel)
