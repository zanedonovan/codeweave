import unittest
from phase22_cohorts import *
from link_driver_probe import rust_link
def row():
    return dict(file='foundation.test.ts',line=475,title='durable fixture',expect_sites=1,parameter_id='..',parameter_origin=dict(binding='it.each',index=2,line=475))
class Integrity(unittest.TestCase):
    def test_domain_and_count(self):
        domain=[(f+'.test.ts',l)for g in SITES.values()for f,ls in g.items()for l in ls]
        self.assertEqual(len(set(domain)),119);self.assertEqual(sum(EXPECT.values()),336)
        self.assertEqual(len(WEAK),18);self.assertTrue(set(WEAK)<=set(domain));self.assertEqual(sum(PARAMETERS.get(k,1)for k in domain),168)
    def test_swapped_parameter_rejected(self):
        s=row();sel={ident(s):s};r=dict(s,reference=dict(status='passed'),rust=dict(status='failed',failure='real controlled error'))
        self.assertEqual(observe('store',[r],sel)[0]['native_raw_pass'],0)
        for c in [dict(r,parameter_id=''),dict(r,parameter_origin=dict(s['parameter_origin'],index=1)),dict(r,rust=None)]:
            with self.assertRaises((ValueError,TypeError)):observe('store',[c],sel)
    def test_real_rust_link_not_compiler_probe(self):
        from pathlib import Path
        self.assertEqual(rust_link(['a.rcgu.o','-o','target','std.rlib']),Path('target'))
        for opts in [['-E','-o','x','a.rcgu.o'],['-c','-o','x','a.rcgu.o'],['-o','x','c.c'],['--version']]:self.assertIsNone(rust_link(opts))
if __name__=='__main__':unittest.main()
