"""Integrity controls for named original sites/transport, not product acceptance tests."""
import unittest
import tempfile
from pathlib import Path
from phase15_cohorts import verified_receipt, digest
from phase15_cohorts import PIN,ROOT,VER,bind,observations,sdict,SUPPORT

class Integrity(unittest.TestCase):
    def setUp(self):
        self.row=dict(file='extraction.test.ts',line=8943,title='C# records example',expect_sites=1)
        self.selected={(8943,self.row['title']):self.row}
        self.record={**self.row,'reference':dict(status='passed'),'rust':dict(status='passed')}
    def read(self):
        return observations('records',dict(cases=[self.record]),self.selected)
    def test_authentic_site_or_fail(self):
        self.assertEqual(self.read()[0]['native_raw_pass'],1)
        self.record['title']='other describe example'
        with self.assertRaisesRegex(ValueError,'identity'):self.read()
    def test_missing_assertions_not_equivalent(self):
        self.record['reference']={'status':'no_assertions'}
        with self.assertRaisesRegex(ValueError,'completed'):self.read()
        self.record['reference']={'status':'passed'}
        self.record['rust']={'status':'skipped'}
        with self.assertRaisesRegex(ValueError,'outcome'):self.read()
    def test_source_count_and_native_failure_provenance(self):
        self.record['expect_sites']=0
        with self.assertRaisesRegex(ValueError,'expect count'):self.read()
        self.record['expect_sites']=1
        self.record['rust']={'status':'failed','failure':'AssertionError: expected stored graph reference'}
        self.assertEqual(self.read()[0]['native_raw_pass'],0)
    def test_changed_observation_at_same_declared_site(self):
        with tempfile.TemporaryDirectory() as w:
            p=Path(w)/'p15-records.json';p.write_bytes(b'{"rust":{"status":"failed","failure":"actual"}}')
            m={'receipts_sha256':{p.name:digest(p.read_bytes())}}
            self.assertEqual(verified_receipt(p,m)['rust']['status'],'failed')
            p.write_bytes(b'{"rust":{"status":"passed"}}')
            with self.assertRaisesRegex(ValueError,'frozen manifest'):verified_receipt(p,m)
    def test_graph_sdk_is_not_raw_extraction_sdk(self):
        m={'binary_sha256':'a'*64,'graph_probe_sha256':'b'*64,'extraction_probe_sha256':'c'*64}
        r={'upstream':PIN,'source_sha256':'s','binary_sha256':m['binary_sha256'],'sdk_probe_sha256':m['graph_probe_sha256'],
           'extract_probe_sha256':m['extraction_probe_sha256'],'transport_sha256':sdict([VER/p for p in SUPPORT['records']],ROOT)}
        bind('records',r,m,'s')
        r['sdk_probe_sha256']=m['extraction_probe_sha256']
        with self.assertRaisesRegex(ValueError,'graph_probe'):bind('records',r,m,'s')
        r['sdk_probe_sha256']=m['graph_probe_sha256'];r['transport_sha256'].popitem()
        with self.assertRaisesRegex(ValueError,'adapter map'):bind('records',r,m,'s')
if __name__=='__main__':unittest.main()
