"""Portable guards on release workflow routing; these tests do not start a hosted runner or Brew."""
from fnmatch import fnmatchcase
from pathlib import Path
import re
import unittest

ROOT=Path(__file__).resolve().parents[1]
CANDIDATE=(ROOT/".github/workflows/release-candidates.yml").read_text()
STABLE=(ROOT/".github/workflows/promote-brew.yml").read_text()

def job(s,name):
    return re.search(r"^  "+re.escape(name)+r":\n(.*?)(?=^  [\w-]+:\n|\Z)",s,re.S|re.M).group(1)

def runs(name,event,ref):
    if event=="push":
        t="branches" if ref.startswith("refs/heads/") else "tags"
        short=ref.split("/",2)[-1]
        pats=re.search(r"^    "+t+r": \[(.+?)\]$",CANDIDATE,re.M).group(1)
        if not any(fnmatchcase(short,x.strip(" '")) for x in pats.split(",")):return False
    # Deliberately interpret only the two restricted QA conditions: unknown
    # expressions cannot silently make this release evidence test pass.
    cond=re.search(r"^    if: github.event_name != 'push' \|\| !startsWith\(github.ref, '([^']+)'\)$",job(CANDIDATE,name),re.M)
    return event!="push" or not ref.startswith(cond.group(1))

class NativeLanes(unittest.TestCase):
    def test_scoped_and_full_routes(self):
        for event,ref,expect in [
            ("push","refs/heads/qa/native-abc",(True,True)),("push","refs/heads/qa/binaries-abc",(True,False)),
            ("push","refs/heads/qa/head-brew-abc",(False,True)),("push","refs/heads/main",(False,False)),
            ("push","refs/heads/qa/unlisted",(False,False)),("push","refs/tags/v1.2.3",(True,True)),
            ("workflow_dispatch","refs/heads/qa/head-brew-abc",(True,True)),
            ("workflow_dispatch","refs/tags/v1.2.3",(True,True))]:
            with self.subTest(event=event,ref=ref):
                self.assertEqual(tuple(runs(n,event,ref) for n in ("native","brew-native")),expect)
    def test_real_native_dependencies_and_test_boundaries(self):
        head=job(CANDIDATE,"brew-native")
        self.assertIn("matrix.host == 'Darwin-x86_64' && 240 || 90",head)
        hosts={"macos-15","macos-15-intel","ubuntu-24.04","ubuntu-24.04-arm"}
        for block in (head,job(CANDIDATE,"native"),job(STABLE,"brew-stable")):
            self.assertEqual(hosts,set(re.findall(r"runner: ([\w.-]+),",block)))
            self.assertNotIn("continue-on-error",block)
        install='          brew install --HEAD zanedonovan/codeweave/codeweave\n'
        test='          brew test --HEAD zanedonovan/codeweave/codeweave\n'
        self.assertEqual(head.count(install),1);self.assertEqual(head.count(test),1)
        self.assertLess(head.index(install),head.index(test))
        for text in ("--ignore-dependencies","--force-bottle","--only-dependencies","--skip-post-install"):
            self.assertNotIn(text,head)
        self.assertIn('test "$(git rev-parse --verify "${rev}^{commit}")" = "$GITHUB_SHA"',head)
        self.assertIn('plugin_stdio.py "$keg/bin/codeweave"',head);self.assertIn('smoke_http.py "$keg/bin/codeweave"',head)
    def test_no_qa_promotion(self):
        draft=job(CANDIDATE,"draft")
        self.assertRegex(draft,r"if: github.event_name == 'workflow_dispatch' && inputs.stage_draft && github.ref_type == 'tag'\n")
        self.assertIn("needs: [verify, brew-native, coverage, source-truth, whole-bodies, full-local-parity, mutation]",draft)
        self.assertNotIn("always()",draft)
        self.assertIn("needs: [native]",job(CANDIDATE,"verify"))
        self.assertEqual(CANDIDATE.count("contents: write"),1)
        self.assertIn("contents: write",draft)
