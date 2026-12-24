import copy
import unittest
from pathlib import Path
import phase27_cohorts as c

class Accounting(unittest.TestCase):
    def test_exact_pinned_source_population(self):
        sites=set();count=0;static=0
        for p in c.SITES:
            sel,_=c.select(p,c.ROOT.parent/'upstream')
            seen={c.ident(x)[:2]:x['expect_sites']for x in sel.values()}
            self.assertFalse(seen.keys() & sites)
            sites|=seen.keys();count+=len(sel);static+=sum(seen.values())
        self.assertEqual((len(sites),count,static),(60,80,184))
    def test_fixed_parameter_identity_not_collapsible(self):
        sel,_=c.select('p25-receiver-repeat',c.ROOT.parent/'upstream')
        rows=[dict(**r,reference=dict(status='passed'),rust=dict(status='failed',failure='controlled refusal'))for r in sel.values()]
        self.assertEqual(len(c.observe({'cases':rows},sel)),32)
        bad=copy.deepcopy(rows);next(x for x in bad if x.get('parameter_origin'))['parameter_origin']['index']+=1
        with self.assertRaises(ValueError):c.observe({'cases':bad},sel)
        with self.assertRaises(ValueError):c.observe({'cases':rows[:-1]},sel)
        with self.assertRaises(ValueError):c.observe({'cases':rows+[rows[0]]},sel)
        bad=copy.deepcopy(rows);bad[0]['rust']=None
        with self.assertRaises(ValueError):c.observe({'cases':bad},sel)

if __name__=='__main__':unittest.main()
