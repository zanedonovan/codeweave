"""Accounting guard tests use synthetic unit rows, not credited original fixtures."""
import unittest
from phase28_cohorts import NEW,observe_new,observe_repeat
from phase17_cohorts import ident

class GuardTests(unittest.TestCase):
    def row(self,file,line,expects):
        return dict(file=file,line=line,title='unit only',expect_sites=expects,parameter_id=None,parameter_origin=None,condition=None)
    def test_reference_only_helper_cannot_add_native_credit(self):
        row=self.row('startup-handshake.test.ts',31,2)
        ref=dict(status='passed',observed_assertion_calls=2,asserted=True)
        s={ident(row):row}
        result,rows=observe_new('mcp',dict(counts={'reference':{'actual':1,'passed':1},'rust':{'actual':0,'passed':0}},cases=[dict(**row,reference=ref,rust=None,native_scope='no native helper')]),s)
        self.assertEqual(result['reference_only'],1)
        with self.assertRaises((ValueError,RuntimeError,AssertionError)):
            observe_new('mcp',dict(cases=[dict(**row,reference=ref,rust=ref)]),s)
    def test_unasserted_native_never_pairs_and_duplicate_row_refused(self):
        row=self.row('git-hooks.test.ts',50,7);s={ident(row):row}
        ref=dict(status='passed',assertion_calls=15)
        nat=dict(status='failed',assertion_calls=0,failure='unit only')
        with self.assertRaises((ValueError,RuntimeError,AssertionError)):
            observe_new('store',dict(cases=[dict(**row,reference=ref,rust=nat)]),s)
        good=dict(**row,reference=ref,rust=dict(status='passed',assertion_calls=15))
        with self.assertRaises((ValueError,RuntimeError,AssertionError)):
            observe_new('store',dict(cases=[good,good]),s)
    def test_contradictory_execution_metadata_refused(self):
        row=self.row('mcp-startup-orphan.test.ts',86,2);row['condition']='posix';s={ident(row):row}
        actual=dict(status='passed',observed_assertion_calls=2,asserted=True)
        counts={'reference':{'actual':1,'passed':1},'rust':{'actual':1,'passed':1}}
        good=dict(**row,reference=actual,rust=actual)
        self.assertEqual(observe_new('mcp',dict(cases=[good],counts=counts),s)[0]['paired'],1)
        disallowed=[dict(good,condition=None),dict(good,reference=dict(actual,asserted=False)),
                    dict(good,rust=dict(actual,asserted=False)),dict(good,native_scope='unsupported')]
        for c in disallowed:
            with self.assertRaises((ValueError,RuntimeError,AssertionError)):
                observe_new('mcp',dict(cases=[c],counts=counts),s)
        with self.assertRaises((ValueError,RuntimeError,AssertionError)):
            observe_new('mcp',dict(cases=[good],counts={}),s)
    def test_repeat_status_transition_counts_without_new_identity(self):
        row=self.row('resolution.test.ts',1970,2);s={ident(row):row}
        a=dict(**row,reference=dict(status='passed'),rust=dict(status='failed',failure='unit only'))
        b=dict(**row,reference=dict(status='passed'),rust=dict(status='passed'))
        counts,rows=observe_repeat({'cases':[b]},{'cases':[a]},s)
        self.assertEqual(counts['gains'],1);self.assertEqual(counts['losses'],0)
        self.assertEqual(len(NEW),20)

if __name__=='__main__':unittest.main()
