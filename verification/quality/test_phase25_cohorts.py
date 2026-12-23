import copy
import unittest
import phase25_cohorts as c

class Accounting(unittest.TestCase):
    def test_exact_pinned_source_population(self):
        sites=set();count=0
        for p in c.SITES:
            sel,_=c.select(p,c.ROOT.parent/'upstream')
            seen={(x['file'],x['line'])for x in sel.values()}
            self.assertFalse(seen&sites);sites|=seen
            count+=sum(x['expect_sites']for x in sel.values())
        self.assertEqual((len(sites),count),(68,195))
    def test_reference_only_mock_not_credited(self):
        sel,_=c.select('extract',c.ROOT.parent/'upstream')
        rows=[dict(**r,reference=dict(status='passed',asserted=True,observed_assertion_calls=1),native=None,reason='no native injected mock')for r in sel.values()]
        counts,_=c.observe('extract',rows,sel);self.assertEqual(counts['reference_only'],23)
        bad=copy.deepcopy(rows);bad[0]['native']={'status':'passed'}
        with self.assertRaises((ValueError,AssertionError)):c.observe('extract',bad,sel)
    def test_store_actual_assertions_and_exclusions(self):
        sel,_=c.select('store',c.ROOT.parent/'upstream')
        rows=[dict(**r,reference=dict(status='passed',assertion_calls=1),rust=None if (r['file'],r['line'])in c.REF_ONLY_STORE else dict(status='passed',assertion_calls=1),native_exclusion='original-only' if (r['file'],r['line'])in c.REF_ONLY_STORE else None)for r in sel.values()]
        counts,_=c.observe('store',rows,sel);self.assertEqual((counts['paired'],counts['reference_only']),(17,5))
        bad=copy.deepcopy(rows);next(x for x in bad if x['rust'])['rust']['assertion_calls']=0
        with self.assertRaises((ValueError,AssertionError)):c.observe('store',bad,sel)
        bad=copy.deepcopy(rows);next(x for x in bad if x['rust'] is None)['rust']={'status':'passed','assertion_calls':1}
        with self.assertRaises((ValueError,AssertionError)):c.observe('store',bad,sel)

if __name__=='__main__':unittest.main()
