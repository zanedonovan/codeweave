"""Guard the selector/validator with synthetic changes, not release claims."""
import copy,json,unittest
import fresh_sync as F
class AdditionalShard(unittest.TestCase):
 def setUp(self):
    report=json.loads(F.RUN.with_name('phase10.json').read_text())
    # Historical observations only supply the shapes for tampering checks.
    self.stamp={'run_attempt':'3','commit':'b'*40,'run_id':'55'}
    self.member={'member_sha256':'5'*64};report.update(binary_sha256=self.member['member_sha256'],transport_sha256=F.drivers())
    self.bundle=dict(stamp=self.stamp,member=self.member,exit=0,report=report)
    self.sites={('__tests__/'+r['file'],r['line']):dict(source_sha256=F.SOURCES[r['file'].removesuffix('.test.ts')],full_title=r['title']) for r in report['cases']}
 def accept(self,b,prior=()):return F.validate(b,stamp=self.stamp,member=self.member,sites=self.sites,other=prior)
 def test_shape_is_disjoint_and_exact(self):
    self.assertEqual(len(self.accept(self.bundle)),47)
    with self.assertRaises(ValueError):self.accept(self.bundle,prior={next(iter(self.sites))})
 def test_stale_substituted_and_unasserted_never_count(self):
    for change in ['attempt','member','extra','missing','duplicate','noassert','wrong_group','other_binary','driver','source','assert_count','failed']:
        b=copy.deepcopy(self.bundle);d=b['report'];rows=d['cases']
        if change=='attempt':b['stamp']['run_attempt']='2'
        elif change=='member':b['member']['member_sha256']='a'*64
        elif change=='extra':rows.append(rows[0])
        elif change=='missing':rows.pop()
        elif change=='duplicate':rows[-1]=rows[0]
        elif change=='noassert':rows[0]['rust']['phase']='reference_only'
        elif change=='wrong_group':rows[0]['title']='different '+rows[0]['title']
        elif change=='other_binary':d['binary_sha256']='0'*64
        elif change=='driver':d['transport_sha256']={}
        elif change=='source':d['inputs_sha256']={}
        elif change=='assert_count':rows[0]['expect_sites']+=1
        elif change=='failed':b['exit']=1
        with self.subTest(change=change),self.assertRaises(ValueError):self.accept(b)
