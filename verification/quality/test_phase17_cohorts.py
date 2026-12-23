import copy,unittest
from phase17_cohorts import observe,distinct_es,ident,WIN,EMPTY,WINDOWS,NO_ASSERT

def row(file,line,title='one'):
    return dict(file=file,line=line,title=title,parameter_origin=None,parameter_id=None,condition=None,expect_sites=1,reference={'status':'passed'},rust={'status':'passed'})
class AuthenticCohorts(unittest.TestCase):
    def test_scoped_repeats_are_not_extra_successes(self):
        old={'binary_sha256':'x','cases':[row('resolution.test.ts',n) for n in range(29)]};more=[row('resolution.test.ts',100+n) for n in range(3)]
        sel={ident(r):r for r in more};all_rows={**old,'cases':copy.deepcopy(old['cases']+more)}
        self.assertEqual(distinct_es(all_rows,old,sel),more)
        for f,v in [('parameter_origin',{'line':10}),('rust',{'status':'failed','failure':'x'}),('reference',{'status':'skipped'}),('title','a different case')]:
            c=copy.deepcopy(all_rows);c['cases'][1][f]=v
            with self.assertRaises(ValueError):distinct_es(c,old,sel)
    def test_platform_and_early_return_are_different(self):
        cases=[{**row(f,l),'condition':'windows' if (f,l)==WIN else None,'not_attempted':WINDOWS if (f,l)==WIN else NO_ASSERT,'reference':None,'rust':None} for f,l in [WIN,EMPTY]]
        selected={ident(r):{k:r[k] for k in ('file','line','title','expect_sites','condition')} for r in cases};hook=dict(file=EMPTY[0],line=55,reference='Error: expected any number of assertion, but got none',rust='Error: expected any number of assertion, but got none')
        self.assertEqual(observe('corpus',cases,selected,hook)[0],dict(platform_skipped=1,no_linux_assertions=1))
        for invalid in [dict(hook,rust='dependency not called'),{},dict(hook,line=329)]:
            with self.assertRaises(ValueError):observe('corpus',cases,selected,invalid)
        wrong=copy.deepcopy(cases);wrong[1]['rust']={'status':'passed'}
        with self.assertRaises(ValueError):observe('corpus',wrong,selected,hook)
    def test_full_title_and_failed_observations(self):
        r=row('drupal.test.ts',402);sel={ident(r):{k:r[k] for k in ('file','line','title','expect_sites','condition')}}
        for d in [{'rust':{'status':'failed'}},{'rust':{'status':'pending'}},{'title':'other group same leaf'}, {'expect_sites':0}]:
            with self.assertRaises(ValueError):observe('drupal',[{**r,**d}],sel)
        c={**r,'rust':{'status':'failed','failure':'Error: original site missing'}}
        self.assertEqual(observe('drupal',[c],sel)[0],{'paired':1,'native_raw_pass':0})
if __name__=='__main__':unittest.main()
