import copy
import unittest
from phase21_cohorts import SITES, EXPECT, WEAK, ident, observe

def fixture(f,l):
    title='profile test '+str(l)
    return dict(file=f,line=l,title=title,expect_sites=1,reference={'status':'passed','asserted':True,'observed_assertion_calls':1},rust={'failure':'AssertionError: expected different row','status':'failed','asserted':True,'observed_assertion_calls':1})

class Integrity(unittest.TestCase):
    def test_domain(self):
        domain=[(f+'.test.ts',l)for files in SITES.values()for f,ls in files.items()for l in ls]
        self.assertEqual(len(set(domain)),128);self.assertEqual(sum(EXPECT.values()),380)
        self.assertEqual(len(WEAK),16);self.assertTrue(set(WEAK)<=set(domain));self.assertEqual({f for f,l in WEAK},{'extraction.test.ts'})
    def test_reference_only_cannot_be_native_pass(self):
        c=fixture('php-property-receiver-resolution.test.ts',313); sel={ident(c):{k:c[k] for k in ("file","line","title","expect_sites")}}
        with self.assertRaises((ValueError,RuntimeError,AssertionError)):observe('php',[c],sel)
        c['rust']=None;c['reason']='No corresponding native matcher'
        ct,rows=observe('php',[c],sel);self.assertEqual(ct.get('paired',0),0);self.assertIsNone(rows[0]['native'])
    def test_actual_assertions_and_unique_ids(self):
        c=fixture('frontload-hook.test.ts',141);s={ident(c):{k:c[k] for k in ("file","line","title","expect_sites")}}
        self.assertEqual(observe('prompt',[c],s)[0]['native_raw_pass'],0)
        for t in [[],[c,c], [dict(c,rust=dict(c['rust'],status='passed',observed_assertion_calls=0,asserted=False))],[dict(c,line=140)]]:
            with self.assertRaises((ValueError,RuntimeError,AssertionError)):observe('prompt',t,s)
if __name__=='__main__':unittest.main()
