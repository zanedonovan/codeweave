"""Integrity checks for the compatibility harness itself, not subject-program coverage."""
import copy
import subprocess
import tempfile
import unittest
from pathlib import Path
from run import FILES, checked_cases, pinned_tests


def synthetic_summary():
    suites = [{"name":f"{n}.test.ts","status":"passed","message":"",
               "assertionResults":[{"fullName":"test body","status":"passed"}]} for n in FILES]
    return {"success":True,"testResults":suites,"numPassedTests":4,"numFailedTests":0}


class VerifierIntegrity(unittest.TestCase):
    def checked(self, summary, code=0, stderr=""):
        return checked_cases(summary,code,stderr,"/tmp/example",expected_count=4)

    def test_exit_and_global_success_must_agree_with_every_assertion(self):
        clean = synthetic_summary()
        self.assertEqual(len(self.checked(clean)),4)
        with self.assertRaises(ValueError): self.checked(clean,1)
        for override in ({"success":False},{"numFailedTests":1},{"numPassedTests":0}):
            with self.subTest(override=override), self.assertRaises(ValueError):
                self.checked({**clean,**override})

    def test_only_genuine_assertion_failures_can_form_a_negative_measurement(self):
        broken = synthetic_summary()
        suite = broken["testResults"][0]
        suite.update(status="failed")
        suite["assertionResults"][0].update(status="failed",failureMessages=["Expected 1; received 0"])
        broken.update(success=False,numPassedTests=3,numFailedTests=1)
        self.assertEqual(next(iter(self.checked(broken,1).values()))["failure"], "Expected 1; received 0")
        with self.assertRaises(ValueError): self.checked(broken,0)
        for key in ("errors","unhandledErrors","numRuntimeErrorTestSuites"):
            with self.subTest(key=key), self.assertRaises(ValueError):
                self.checked({**broken,key:1},1)
        with self.assertRaises(ValueError): self.checked(broken,1,"Vitest caught 1 unhandled rejection")
        suite["message"]="afterAll: failed cleanup"
        with self.assertRaises(ValueError): self.checked(broken,1)

    def test_worker_failure_inconsistent_suite_or_missing_cases_rejected(self):
        broken = synthetic_summary()
        broken["testResults"][0]["status"]="failed"
        with self.assertRaises(ValueError): self.checked(broken,1)
        broken = synthetic_summary()
        broken["testResults"][0]["assertionResults"][0]["status"]="pending"
        with self.assertRaises(ValueError): self.checked(broken)
        broken = synthetic_summary()
        broken["testResults"][0]=copy.deepcopy(broken["testResults"][1])
        with self.assertRaises(ValueError): self.checked(broken)

    def test_pinned_input_rejects_staged_unstaged_and_extra_source(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            def git(*args):
                return subprocess.check_output(["git","-C",d,*args],stderr=subprocess.DEVNULL)
            (root/"__tests__").mkdir(); (root/"src").mkdir()
            git("init","-q");git("config","user.email","fixture@localhost");git("config","user.name","fixture")
            for f in FILES: (root/"__tests__"/f"{f}.test.ts").write_bytes(f.encode())
            source=root/"src/main.ts";source.write_text("export const n = 1")
            git("add",".");git("commit","-qm","fixture")
            revision=git("rev-parse","HEAD").decode().strip()
            self.assertEqual(pinned_tests(root,revision),{k:k.encode() for k in FILES})
            source.write_text("export const n = 2")
            with self.assertRaisesRegex(ValueError,"tracked modifications"): pinned_tests(root,revision)
            git("add","src/main.ts")
            with self.assertRaisesRegex(ValueError,"tracked modifications"): pinned_tests(root,revision)
            git("restore","--staged","--worktree","--","src/main.ts")
            (root/"src/extra.ts").write_text("extra")
            with self.assertRaisesRegex(ValueError,"untracked inputs"): pinned_tests(root,revision)


if __name__ == "__main__": unittest.main()
