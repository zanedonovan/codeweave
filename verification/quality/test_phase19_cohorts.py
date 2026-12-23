import copy
import unittest
from phase19_cohorts import observe, ident

class Phase19(unittest.TestCase):
    def test_retention_and_assertion_credit_are_independent(self):
        def status(n,ok):return dict(status='passed' if ok else 'failed',observed_assertion_calls=n,asserted=bool(n),
            **({} if ok else {'failure':'Error: expected any number of assertion, but got none'}))
        site=dict(file='context.test.ts',line=365,title='Context Edge cases should truncate long code blocks',expect_sites=1,condition=None,parameter_origin=None)
        r=dict(**site,reference=status(1,True),default=status(0,False),retained=status(1,True));sel={ident(site):site}
        count,rows=observe('context',[r],sel)
        self.assertEqual(count,{'paired':1,'native_raw_pass':0,'alternate_retained_pass':1,'original_asserted_pass':1})
        self.assertEqual(rows[0]['native'],r['default'])
        for mode,params in [('default',{'status':'passed'}),('reference',{'asserted':False}),('retained',{'observed_assertion_calls':True}),('default',{'failure':''})]:
            bad=copy.deepcopy(r);bad[mode].update(params)
            with self.assertRaises((ValueError,RuntimeError)):observe('context',[bad],sel)
        unasserted=dict(r,reference=status(0,False))
        self.assertEqual(observe('context',[unasserted],sel)[0]['original_asserted_pass'],0)
        unasserted['reference']['failure']='unrelated compiler problem'
        with self.assertRaises((ValueError,RuntimeError)):observe('context',[unasserted],sel)
    def test_no_invented_or_duplicated_other_rows(self):
        site=dict(file='scip-sync.test.ts',line=110,title='sync case',expect_sites=2,condition=None,parameter_origin=None)
        r=dict(**site,reference={'status':'passed'},rust={'status':'failed','failure':'AssertionError: expected identity'})
        sel={ident(site):site};self.assertEqual(observe('scip',[r],sel)[0],{'paired':1,'native_raw_pass':0,'original_asserted_pass':1})
        for cases in ([],[r,r],[dict(r,rust={'status':'pending'})],[dict(r,title='same leaf, other group')]):
            with self.assertRaises((ValueError,RuntimeError)):observe('scip',cases,sel)
if __name__=='__main__':unittest.main()
