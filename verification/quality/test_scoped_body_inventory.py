import copy
import unittest

from scoped_body_inventory import attach, bind_subject


class NewBodyEvidence(unittest.TestCase):
    def setUp(self):
        self.by = {('example.test.ts','API returns data'):dict(title='API returns data',file='example.test.ts',line=6,expect_sites=1)}
        self.files={'__tests__/example.test.ts':{'cases':[dict(title='returns data', line=6)]}}
        self.row=dict(next(iter(self.by.values())),reference={'status':'passed'},rust={'status':'failed','failure':'differing payload','phase':'body_assertion_failed'})
    def mark(self,rows,kind='wal'):
        files=copy.deepcopy(self.files)
        return attach(kind,{'cases':rows},self.by,files,'unchanged_scoped_test'),files
    def test_wal_and_edge_probe_are_different_native_operations(self):
        manifest={'edge_probe_sha256':'a'*64, 'wal_probe_sha256':'b'*64}
        for name,other in [('edge','wal'),('wal','edge')]:
            bind_subject(name,{'probe_sha256':manifest[name+'_probe_sha256']},manifest)
            with self.assertRaises(ValueError):
                bind_subject(name,{'probe_sha256':manifest[other+'_probe_sha256']},manifest)
    def test_failed_real_assertion_is_not_a_pass(self):
        stats,files=self.mark([self.row])
        self.assertEqual((stats['paired'],stats['passed'],stats['failed']),(1,0,1))
        self.assertEqual(files['__tests__/example.test.ts']['cases'][0]['evidence']['unchanged_scoped_test']['port']['phase'],'body_assertion_failed')
    def test_identity_and_missing_responses_not_credit(self):
        for rows in ([],[self.row,self.row],[dict(self.row,title='different test')],[dict(self.row,line=4)],[dict(self.row,expect_sites=0)],[dict(self.row,rust=None)],[dict(self.row,reference={'status':'failed'})],[dict(self.row,rust={'status':'failed'})]):
            with self.subTest(rows=rows), self.assertRaises(ValueError):self.mark(rows)
    def test_provider_mock_uncounted_not_a_missing_engine_pass(self):
        old=next(iter(self.by.values()));case=dict(old,file='source-provider.test.ts');key=(case['file'],case['title']);self.by={key:case}
        self.files={'__tests__/source-provider.test.ts':{'cases':[dict(title='returns data',line=6)]}}
        r=dict(case,reference={'status':'passed'},rust=None)
        stats,files=self.mark([r],'config')
        self.assertEqual(stats,{'reference_only':1})
        self.assertNotIn('evidence',files['__tests__/source-provider.test.ts']['cases'][0])
        with self.assertRaises(ValueError):self.mark([dict(r,rust={'status':'passed'})],'config')
if __name__=='__main__':unittest.main()
