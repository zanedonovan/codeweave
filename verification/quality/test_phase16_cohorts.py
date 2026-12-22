"""Reject swapped parameter inputs, fabricated platform outcomes and unbound raw observations."""
import unittest
from phase16_cohorts import observe
class Integrity(unittest.TestCase):
    def item(self,file,line,title,*,parameter=None,origin=None,condition=None,reference=None,rust=None):
        s=dict(file=file,line=line,title=title,expect_sites=1,parameter_id=parameter,parameter_origin=origin,condition=condition)
        c=dict(s,reference=reference,rust=rust,platform_skipped=(condition=='windows'))
        return {(file,line,title):s},c
    def test_variant_and_input_correspond(self):
        origin={'binding':'cases','index':3,'line':1941};a={'status':'passed'}
        selected,c=self.item('resolution.test.ts',1970,'C#',parameter='C#',origin=origin,reference=a,rust=a)
        def run():return observe('receivers',{'cases':[c]},selected)
        self.assertEqual(run()[0]['native_raw_pass'],1)
        c['parameter_origin']=dict(origin,index=4)
        with self.assertRaisesRegex(ValueError,'loop row'):run()
    def test_platform_is_not_reference_only(self):
        selected,c=self.item('security.test.ts',469,'windows',condition='windows')
        def run():return observe('mcp',{'cases':[c]},selected)
        self.assertEqual(run()[0],{'platform_skipped':1});c['reference']={'status':'passed'}
        with self.assertRaisesRegex(ValueError,'unexecuted'):run()
        selected,c=self.item('security.test.ts',402,'mock',reference={'status':'passed'})
        self.assertEqual(run()[0],{'reference_only':1});c['rust']={'status':'passed'}
        with self.assertRaisesRegex(ValueError,'reference-only'):run()
    def test_skipped_or_undocumented_failure_not_an_attempt(self):
        selected,c=self.item('watcher.test.ts',278,'test',reference={'status':'passed'},rust={'status':'failed','failure':'expected A, received B'})
        def run():return observe('watch',{'cases':[c]},selected)
        self.assertEqual(run()[0]['paired'],1);c['rust']={'status':'skipped'}
        with self.assertRaisesRegex(ValueError,'outcome'):run()
        c['rust']={'status':'failed'}
        with self.assertRaisesRegex(ValueError,'without a real'):run()
    def test_duplicate_titles_may_not_replace_missing_variant(self):
        a,c=self.item('resolution.test.ts',1970,'Go',reference={'status':'passed'},rust={'status':'passed'})
        with self.assertRaisesRegex(ValueError,'repeated'):observe('receivers',{'cases':[c,c]},a)
if __name__=='__main__':unittest.main()
