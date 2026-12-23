import copy
import unittest
from pathlib import Path
import phase18_cohorts as c
from compare_coverage import compare

def row(file, line, status='passed'):
    return dict(file=file,line=line,title='group case '+str(line),expect_sites=1,condition=None,parameter_origin=None,
                reference={'status':'passed'},rust={'status':status,**({'failure':'AssertionError: differ'} if status=='failed' else {})})

class Phase18(unittest.TestCase):
    def test_native_miss_and_ref_only(self):
        rows=[row('portal-code-search.test.ts',42,'failed'),row('portal-code-search.test.ts',222)]
        rows[1].update(rust=None,not_attempted='deferred graph expansion or popularity backend')
        selected={c.ident(r):{k:r[k] for k in ('file','line','title','expect_sites','condition','parameter_origin')} for r in rows}
        count,_=c.observe('portal',rows,selected)
        self.assertEqual(count,{'paired':1,'native_raw_pass':0,'reference_only':1})
        for i,k,v in [(1,'rust',{'status':'passed'}),(0,'expect_sites',2),(0,'title','foreign group'),(0,'rust',{'status':'failed','failure':''}),(0,'rust',None)]:
            bad=copy.deepcopy(rows);bad[i][k]=v
            with self.assertRaises((ValueError,RuntimeError,AssertionError)):c.observe('portal',bad,selected)
        with self.assertRaises((ValueError,RuntimeError,AssertionError)):c.observe('portal',[rows[0],rows[0]],selected)
    def test_distinct_transport(self):
        h='0'*64;other='1'*64
        manifest=dict(binary_sha256=h,portal_probe_sha256=other,batch_probe_sha256='2'*64)
        c.artifacts('portal',dict(binary_sha256=h,probe_sha256=other),manifest)
        with self.assertRaises((ValueError,RuntimeError,AssertionError)):
            c.artifacts('portal',dict(binary_sha256=h,probe_sha256=manifest['batch_probe_sha256']),manifest)
    def test_coverage_comparison_not_a_changed_denominator_gain(self):
        counts=lambda lines,branches:{'lines':{'hit':lines,'total':10},'branches':{'hit':1,'total':branches}}
        old=('a',{'same':'x','edit':'o'},{'same':'first_party','edit':'first_party'},
             {'same':counts(2,3),'edit':counts(1,1)},'rust','llvm','up')
        new=('b',{'same':'x','edit':'n','new':'z'},{'same':'first_party','edit':'first_party','new':'first_party'},
             {'same':counts(3,4),'edit':counts(8,3),'new':counts(7,2)},'rust','llvm','up')
        q=compare(old,new)
        rows={(r['metric'],r['basis']):r for r in q['counts']}
        self.assertEqual(rows['lines','identical_source_and_denominator']['new_hit'],3)
        self.assertNotIn(('branches','identical_source_and_denominator'),rows)
        self.assertEqual(rows['lines','changed_source_or_group']['new_hit'],8)
        self.assertEqual(rows['branches','newly_measured']['old_total'],0)
        with self.assertRaises(ValueError):compare(old,(*new[:-1],'changed original'))
if __name__=='__main__':unittest.main()
