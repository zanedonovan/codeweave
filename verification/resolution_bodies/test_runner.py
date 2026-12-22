import importlib.util
import unittest
from pathlib import Path
src=Path(__file__).with_name('run.py');s=importlib.util.spec_from_file_location('resolution_replay',src);r=importlib.util.module_from_spec(s);s.loader.exec_module(r)

class WholeBodies(unittest.TestCase):
 def setUp(self):
  self.decls=[{'file':'resolution.test.ts','title':'suite one','line':10},{'file':'resolution.test.ts','title':'suite two','line':22}]
  self.obs={(c['file'],c['title']):{'status':'passed'} for c in self.decls}
 def test_missing_duplicate_and_alternate_test_from_same_file(self):
  a,b=self.obs
  for source,ref,native in [
   (self.decls,{a:self.obs[a]},self.obs),(self.decls,self.obs,{b:self.obs[b]}),
   (self.decls,self.obs,{a:self.obs[a],(a[0],'different title'):self.obs[b]}),
   (self.decls+[self.decls[0]],self.obs,self.obs)]:
   with self.subTest(ref=ref,native=native),self.assertRaises(ValueError):r.bind(source,ref,native)
 def test_refusal_is_attempted_not_equivalent_to_asserted(self):
  one,two=self.obs;native={one:{'status':'failed','failure':'Error: NATIVE_INDEX_REFUSED: Error: extract x'},two:{'status':'failed','failure':'AssertionError: expected 0'}}
  got=[c['rust']['phase'] for c in r.bind(self.decls,self.obs,native)]
  self.assertEqual(got,['native_index_refused_before_assertions','body_assertion_failed'])
  with self.assertRaises(ValueError):r.bind(self.decls,self.obs,{**native,one:{'status':'failed','failure':'TypeError: missing API'}})
if __name__=='__main__':unittest.main()
