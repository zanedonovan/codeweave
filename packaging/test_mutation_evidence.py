import copy
import unittest

from mutation_evidence import ADAPTER, WORKSPACE, verify

REV = "1" * 40


class Mutations(unittest.TestCase):
    def setUp(self):
        self.workspace = dict(commit=REV, suite="current", results=[
            dict(mutation=name,state="killed",failing_tests=["contract"]) for name in sorted(WORKSPACE)])
        self.adapter = dict(revision=REV, results=[dict(name=name,baseline="passed",outcome="killed",test="scope")
                                              for name in sorted(ADAPTER)])
    def test_exact_reports(self):
        verify(self.workspace, self.adapter, REV)
    def test_revision_and_denominator_are_immutable(self):
        for rev in ["2"*40, REV[:7]]:
            with self.assertRaises(ValueError): verify(self.workspace,self.adapter,rev)
        for key in ["workspace","adapter"]:
            data = copy.deepcopy(getattr(self,key))
            data["results"][-1]=data["results"][0]
            args = (data,self.adapter) if key=="workspace" else (self.workspace,data)
            with self.assertRaisesRegex(ValueError,"duplicated"): verify(*args,REV)
    def test_timeout_unviable_survived_and_green_baseline_are_not_kills(self):
        for col,val in [("state","survived"),("state","timeout"),("state","unviable"),("failing_tests",[])]:
            data=copy.deepcopy(self.workspace); data["results"][0][col]=val
            with self.assertRaises(ValueError): verify(data,self.adapter,REV)
        data=copy.deepcopy(self.adapter);data["results"][0]["baseline"]="failed"
        with self.assertRaises(ValueError): verify(self.workspace,data,REV)
