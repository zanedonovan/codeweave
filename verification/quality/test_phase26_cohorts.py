import copy
import unittest
import phase26_cohorts as c

class Accounting(unittest.TestCase):
    def test_exact_pinned_source_population(self):
        sites=set();count=0;new=0
        for p in c.SITES:
            sel,_=c.select(p,c.ROOT.parent/'upstream')
            seen={(x['file'],x['line'])for x in sel.values()}
            self.assertFalse(seen&sites);sites|=seen
            count+=sum(x['expect_sites']for x in sel.values())
            new+=sum(x['expect_sites']for x in sel.values() if (x['file'],x['line'])in c.NEW)
        self.assertEqual((len(sites),count,len(sites&c.NEW),new),(99,317,16,47))
    def test_original_only_cannot_be_native_pass(self):
        sel,_=c.select('mcp',c.ROOT.parent/'upstream')
        rows=[dict(**r,reference=dict(status='passed',asserted=True,observed_assertion_calls=1),rust=None,unpaired_reason='original-only')for r in sel.values()]
        counts,_=c.observe('mcp',rows,sel);self.assertEqual(counts['reference_only'],14)
        bad=copy.deepcopy(rows);bad[0]['rust']={'status':'passed'}
        with self.assertRaises((ValueError,AssertionError)):c.observe('mcp',bad,sel)
    def test_lifecycle_repeated_and_unsupported_separate(self):
        sel,_=c.select('store',c.ROOT.parent/'upstream')
        rows=[dict(**r,reference=dict(status='passed',assertion_calls=1),rust=None if (r['file'],r['line'])in c.REF_ONLY_STORE else dict(status='passed',assertion_calls=1),native_exclusion='original-only' if (r['file'],r['line'])in c.REF_ONLY_STORE else None)for r in sel.values()]
        ct,_=c.observe('store',rows,sel);self.assertEqual((ct['paired'],ct['reference_only']),(18,1))
        bad=copy.deepcopy(rows);next(x for x in bad if x['rust'])['rust']['assertion_calls']=0
        with self.assertRaises((ValueError,AssertionError)):c.observe('store',bad,sel)
        bad=copy.deepcopy(rows);next(x for x in bad if x['rust'] is None)['rust']={'status':'passed','assertion_calls':1}
        with self.assertRaises((ValueError,AssertionError)):c.observe('store',bad,sel)
if __name__=='__main__':unittest.main()
