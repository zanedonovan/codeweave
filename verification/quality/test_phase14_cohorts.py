"""Integrity checks only; synthetic outcomes below are not evidence of product parity."""
import unittest
from phase14_cohorts import bind, observations

class Integrity(unittest.TestCase):
    def setUp(self):
        self.ref={'status':'passed'}
        self.rows=[{'file':'installer-targets.test.ts','line':1439,'expect_sites':2,'title':'table','reference_only':False},
                   {'file':'installer-targets.test.ts','line':1439,'expect_sites':2,'title':'array','reference_only':False},
                   {'file':'installer-targets.test.ts','line':1634,'expect_sites':3,'title':'sweep','reference_only':True}]
        self.sel={(r['line'],r['title']):r for r in self.rows}
        self.r={'cases':[dict(r,reference=self.ref,native=self.ref if not r['reference_only'] else None) for r in self.rows]}
    def read(self): return observations('refresh',self.r,self.sel)[0]
    def test_sweep_not_native(self):
        self.assertEqual(self.read(),{'paired':2,'native_raw_pass':2,'reference_only':1})
        self.r['cases'][-1]['native']=self.ref
        with self.assertRaisesRegex(ValueError,'workflow'):self.read()
    def test_parameter_title_duplicate(self):
        self.r['cases'][1]=self.r['cases'][0]
        with self.assertRaisesRegex(ValueError,'duplicate'):self.read()
    def test_actual_failure_not_credited(self):
        self.r['cases'][0]['native']={'status':'failed','failure':'AssertionError'}
        self.assertEqual(self.read()['native_raw_pass'],1)
        del self.r['cases'][0]['native']['failure']
        with self.assertRaisesRegex(ValueError,'failure'):self.read()
    def test_unasserted_body_not_credited(self):
        self.r['cases'][1]['reference']={'status':'not_asserted'}
        with self.assertRaisesRegex(ValueError,'completed'):self.read()
    def test_probe_vs_cli_identity(self):
        from behavior_inventory import PIN
        m={'binary_sha256':'1'*64,'managed_toml_probe_sha256':'2'*64}
        r={'upstream':PIN,'source_sha256':'pinned','cli_sha256':'1'*64,'helper_sha256':'2'*64}
        bind('refresh',r,m,'pinned')
        r['helper_sha256']=m['binary_sha256']
        with self.assertRaisesRegex(ValueError,'digest'):bind('refresh',r,m,'pinned')
if __name__=='__main__':unittest.main()
