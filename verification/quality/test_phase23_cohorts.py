import unittest
from phase23_cohorts import *
def sample():
    return dict(file='cli-version.test.ts',line=44,title='test version',expect_sites=1,parameter_id='-v',parameter_origin=dict(binding='spelling',line=43,index=1))
class Integrity(unittest.TestCase):
    def test_scoped_domains(self):
        domain=[(f+'.test.ts',l)for g in SITES.values()for f,ls in g.items()for l in ls]
        self.assertEqual(len(set(domain)),107);self.assertEqual(sum(EXPECT.values()),285)
        self.assertEqual(len(WEAK),32);self.assertTrue(WEAK<=set(domain));self.assertEqual(sum(PARAMETERS.get(k,1)for k in domain),123)
    def test_swapped_alias_and_unasserted_positive_refused(self):
        s=sample();sel={ident(s):s};r=dict(s,reference=dict(status='passed',observed_assertion_calls=1,asserted=True),rust=dict(status='failed',failure='real controlled error',asserted=False,observed_assertion_calls=0))
        self.assertEqual(observe('mcp',[r],sel)[0]['native_raw_pass'],0)
        for c in [dict(r,parameter_id='-V'),dict(r,parameter_origin=dict(s['parameter_origin'],index=0)),dict(r,rust=dict(r['rust'],status='passed'))]:
            with self.assertRaises((ValueError,TypeError)):observe('mcp',[c],sel)
    def test_store_empty_loop_is_not_an_assertion(self):
        s=dict(file='security.test.ts',line=263,title='conditional records',expect_sites=1,parameter_id=None,parameter_origin=None)
        r=dict(s,reference=dict(status='failed',failure='expected assertions',assertion_calls=0),rust=dict(status='failed',failure='expected assertions',assertion_calls=0))
        self.assertEqual(observe('store',[r],{ident(s):s})[0]['original_asserted_pass'],0)
        with self.assertRaises(ValueError):observe('store',[dict(r,rust=dict(r['rust'],status='passed'))],{ident(s):s})
    def test_literal_empty_loop_and_wrong_reason(self):
        ref=dict(status='passed',assertion_calls=1)
        raw={'reference':ref,'rust':dict(status='passed',assertion_calls=0)}
        r=dict(file='security.test.ts',line=263,reference=ref,rust=dict(status='failed',assertion_calls=0,failure='Error: expected any number of assertion, but got none'))
        check_conditional(dict(cases=[r],line_263_unguarded=raw))
        with self.assertRaises(ValueError):check_conditional(dict(cases=[dict(r,rust=dict(r['rust'],failure='other error'))],line_263_unguarded=raw))
        with self.assertRaises(ValueError):check_conditional(dict(cases=[r],line_263_unguarded=dict(raw,rust=ref)))
if __name__=='__main__':unittest.main()
