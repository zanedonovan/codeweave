"""Historical fixtures only supply shapes. No test result may authorize release."""
import copy,json,unittest
import fresh_navigation as F
class FreshNavigation(unittest.TestCase):
 def setUp(self):
    report=json.loads(F.RUN.with_name('observed.json').read_text());self.member={'member_sha256':'5'*64};self.stamp={'commit':'7'*40,'run_attempt':'3','run_id':'9'}
    report['harness_sha256']=F.drivers();report['sdk_transport_sha256']=F.Q.digest(F.DRIVERS[3]);report['native_sha256']=self.member['member_sha256']
    self.bundle=dict(stamp=self.stamp,member=self.member,exit=0,report=report)
    self.sites={}
    for r in report['cases']:
        k='__tests__/'+r['file'],r['line']
        s={'source_sha256':F.SOURCES[r['file'].removesuffix('.test.ts')]}
        if k==(F.MULTI_FILE,70):s.update(dynamic=True,title=F.MULTI_TITLE)
        else:s['full_title']=r['title']
        self.sites[k]=s
 def validate(self,b,other=()):return F.validate(b,stamp=self.stamp,member=self.member,sites=self.sites,other=other)
 def test_parameters_are_not_extra_declarations_and_raw_failures_not_hidden(self):
    rows=self.validate(self.bundle);self.assertEqual(len(rows),13);self.assertEqual(sum(len(x['invocations']) for x in rows.values()),19)
    self.assertTrue(any(v['native_raw']=='failed' for v in rows.values()))
    with self.assertRaises(ValueError):self.validate(self.bundle,{next(iter(rows))})
 def test_stale_tampered_duplicate_moved_missing_and_unasserted_are_rejected(self):
    for change in ['attempt','member','digest','fixture','driver','reference','unasserted','fake_fail','new_param','missing','duplicate','changed_group','wrong_line','positive_path_fails']:
        with self.subTest(change=change):
            b=copy.deepcopy(self.bundle);d=b['report'];rs=d['cases'];row=rs[0]
            if change=='attempt':b['stamp']['run_attempt']='2'
            elif change=='member':b['member']['member_sha256']='a'*64
            elif change=='digest':d['native_sha256']='a'*64
            elif change=='fixture':d['fixture_sha256']={}
            elif change=='driver':d['harness_sha256']={}
            elif change=='reference':row['reference']['status']='failed'
            elif change=='unasserted':row['expect_sites']=0
            elif change=='fake_fail':rs[-1]['native']={'status':'failed','failure':'BROKEN TRANSPORT'}
            elif change=='new_param':next(r for r in rs if r['line']==70)['title']+=' extra'
            elif change=='missing':rs.pop()
            elif change=='duplicate':rs[-1]=rs[-2]
            elif change=='changed_group':row['title']='wrong '+row['title']
            elif change=='wrong_line':row['line']+=20
            else:row['native']={'status':'failed','failure':'AssertionError: missing real path'}
            with self.assertRaises(ValueError):self.validate(b)
