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

def route_condition(name):
    match = re.search(r"^    if: (.+)$", job(CANDIDATE, name), re.M)
    return match.group(1) if match else None


STRICT = "github.event_name == 'workflow_dispatch' && (inputs.strict_acceptance || inputs.stage_draft)"
COVERAGE = "(github.event_name == 'push' && startsWith(github.ref, 'refs/heads/qa/coverage-'))"
REFERENCE = "(github.event_name == 'push' && startsWith(github.ref, 'refs/heads/qa/reference-'))"
NATIVE_EXCLUDED = {
    "native": ("refs/heads/qa/head-brew-", "refs/heads/qa/coverage-"),
    "brew-native": ("refs/heads/qa/binaries-", "refs/heads/qa/coverage-", "refs/heads/qa/reference-"),
}


def runs(name, event, ref, *, strict=False, stage=False, verify_success=True, cancelled=False):
    if event == "push":
        t = "branches" if ref.startswith("refs/heads/") else "tags"
        short = ref.split("/", 2)[-1]
        pats = re.search(r"^    " + t + r": \[(.+?)\]$", CANDIDATE, re.M).group(1)
        # GitHub's single '*' does not match '/', unlike Python fnmatch.
        patterns = [x.strip(" '") for x in pats.split(",")]
        if not any(short.count("/") == pattern.count("/") and fnmatchcase(short, pattern)
                   for pattern in patterns):
            return False
    elif event != "workflow_dispatch":
        raise ValueError(f"unmodeled workflow event: {event}")
    # Deliberately recognize only exact reviewed expressions. Unexpected YAML
    # cannot silently pass this small, bounded routing model.
    cond = route_condition(name)
    if name in NATIVE_EXCLUDED:
        excluded = NATIVE_EXCLUDED[name]
        expected = "github.event_name != 'push' || (" + " && ".join(
            f"!startsWith(github.ref, '{prefix}')" for prefix in excluded
        ) + ")"
        if cond != expected:
            raise ValueError(f"unmodeled {name} condition: {cond}")
        return event != "push" or not ref.startswith(excluded)
    if name == "coverage":
        if cond != f"({STRICT}) || {COVERAGE}":
            raise ValueError(f"unmodeled coverage condition: {cond}")
        return (event == "workflow_dispatch" and (strict or stage)) or (
            event == "push" and ref.startswith("refs/heads/qa/coverage-")
        )
    if name in ("source-truth", "whole-bodies", "full-local-parity", "mutation"):
        scoped = (event == "workflow_dispatch" and (strict or stage)) or (
            event == "push" and ref.startswith("refs/heads/qa/reference-")
        )
        expected = f"({STRICT}) || {REFERENCE}"
        if name == "mutation":
            if cond != STRICT:
                raise ValueError(f"unmodeled mutation condition: {cond}")
            return event == "workflow_dispatch" and (strict or stage)
        if name == "full-local-parity":
            full = "${{ !cancelled() && (" + expected + ") && needs.verify.result == 'success' }}"
            if cond != full:
                raise ValueError(f"unmodeled full-local-parity condition: {cond}")
            return scoped and verify_success and not cancelled
        if cond != expected:
            raise ValueError(f"unmodeled {name} condition: {cond}")
        return scoped and verify_success and not cancelled
    raise ValueError(f"unmodeled job: {name}")


class NativeLanes(unittest.TestCase):
    def test_scoped_and_full_routes(self):
        for event, ref, strict, stage, expect in [
            ("push", "refs/heads/qa/native-abc", False, False, (True, True, False)),
            ("push", "refs/heads/qa/binaries-abc", False, False, (True, False, False)),
            ("push", "refs/heads/qa/head-brew-abc", False, False, (False, True, False)),
            ("push", "refs/heads/qa/coverage-abc", False, False, (False, False, True)),
            ("push", "refs/heads/qa/reference-abc", False, False, (True, False, False)),
            ("push", "refs/heads/qa/reference", False, False, (False, False, False)),
            ("push", "refs/heads/main", False, False, (False, False, False)),
            ("push", "refs/heads/qa/unlisted", False, False, (False, False, False)),
            ("push", "refs/heads/qa/coverage", False, False, (False, False, False)),
            ("push", "refs/tags/v1.2.3", False, False, (True, True, False)),
            ("workflow_dispatch", "refs/heads/qa/head-brew-abc", False, False, (True, True, False)),
            ("workflow_dispatch", "refs/heads/qa/coverage-abc", False, False, (True, True, False)),
            ("workflow_dispatch", "refs/heads/qa/coverage-abc", True, False, (True, True, True)),
            ("workflow_dispatch", "refs/heads/qa/reference-abc", False, False, (True, True, False)),
            ("workflow_dispatch", "refs/heads/qa/reference-abc", True, False, (True, True, True)),
            ("workflow_dispatch", "refs/tags/v1.2.3", False, False, (True, True, False)),
            ("workflow_dispatch", "refs/tags/v1.2.3", True, False, (True, True, True)),
            ("workflow_dispatch", "refs/tags/v1.2.3", False, True, (True, True, True)),
        ]:
            with self.subTest(event=event, ref=ref, strict=strict, stage=stage):
                self.assertEqual(
                    tuple(runs(n, event, ref, strict=strict, stage=stage)
                          for n in ("native", "brew-native", "coverage")),
                    expect,
                )

    def test_coverage_only_keeps_other_gates_and_evidence_independent(self):
        jobs = CANDIDATE.split("\njobs:\n", 1)[1]
        self.assertEqual(
            set(re.findall(r"^  ([\w-]+):$", jobs, re.M)),
            {"native", "brew-native", "verify", "coverage", "source-truth",
             "whole-bodies", "full-local-parity", "mutation", "draft"},
        )
        self.assertIsNone(route_condition("verify"))
        self.assertIn("needs: [native]", job(CANDIDATE, "verify"))
        for name in ("source-truth", "whole-bodies"):
            self.assertEqual(route_condition(name), f"({STRICT}) || {REFERENCE}")
        self.assertEqual(route_condition("mutation"), STRICT)
        self.assertEqual(
            route_condition("full-local-parity"),
            "${{ !cancelled() && ((" + STRICT + ") || " + REFERENCE + ") && needs.verify.result == 'success' }}",
        )
        coverage = job(CANDIDATE, "coverage")
        self.assertIn("python3 verification/quality/coverage.py run", coverage)
        self.assertIn('python3 packaging/coverage_evidence.py "$RUNNER_TEMP/candidate-coverage.json" --revision "$GITHUB_SHA"', coverage)
        self.assertIn("name: candidate-workspace-coverage", coverage)
        self.assertIn("if: always()", coverage)
        self.assertIn("path: ${{ runner.temp }}/candidate-coverage.json", coverage)
        self.assertNotIn("continue-on-error", coverage)

    def test_reference_route_requires_verified_native_and_preserves_strict_gate_scope(self):
        names = ("source-truth", "whole-bodies", "full-local-parity", "mutation")
        for event, ref, strict, stage, expected in [
            ("push", "refs/heads/qa/reference-abc", False, False, (True, True, True, False)),
            ("push", "refs/heads/qa/reference", False, False, (False, False, False, False)),
            ("push", "refs/heads/qa/reference-abc/nested", False, False, (False, False, False, False)),
            ("push", "refs/heads/main", False, False, (False, False, False, False)),
            ("push", "refs/heads/qa/native-abc", False, False, (False, False, False, False)),
            ("push", "refs/heads/qa/binaries-abc", False, False, (False, False, False, False)),
            ("push", "refs/heads/qa/head-brew-abc", False, False, (False, False, False, False)),
            ("push", "refs/heads/qa/coverage-abc", False, False, (False, False, False, False)),
            ("push", "refs/tags/v1.2.3", False, False, (False, False, False, False)),
            ("workflow_dispatch", "refs/heads/qa/reference-abc", False, False, (False, False, False, False)),
            ("workflow_dispatch", "refs/heads/qa/reference-abc", True, False, (True, True, True, True)),
            ("workflow_dispatch", "refs/tags/v1.2.3", False, True, (True, True, True, True)),
        ]:
            with self.subTest(event=event, ref=ref, strict=strict, stage=stage):
                self.assertEqual(
                    tuple(runs(n, event, ref, strict=strict, stage=stage) for n in names),
                    expected,
                )
        for name in names[:-1]:
            self.assertFalse(runs(name, "push", "refs/heads/qa/reference-abc", verify_success=False))
            self.assertFalse(runs(name, "push", "refs/heads/qa/reference-abc", cancelled=True))
        for name in ("source-truth", "whole-bodies"):
            block = job(CANDIDATE, name)
            self.assertIn("needs: [verify]", block)
            self.assertIn("name: verified-native-candidates-${{ github.run_attempt }}", block)
            self.assertIn("if: always()", block)
        source = job(CANDIDATE, "source-truth")
        self.assertIn("name: candidate-exact-reference", source)
        self.assertIn('"$rc" > "$evidence/raw-exit-code"', source)
        whole = job(CANDIDATE, "whole-bodies")
        self.assertIn("name: candidate-original-body-evidence-${{ github.run_attempt }}", whole)
        self.assertIn("candidate-run.json", whole)
        full = job(CANDIDATE, "full-local-parity")
        self.assertIn("needs: [verify, whole-bodies]", full)
        self.assertNotIn("needs.whole-bodies.result == 'success'", full)
        self.assertIn("name: candidate-original-body-evidence-${{ github.run_attempt }}", full)
        self.assertIn("name: candidate-full-local-parity-${{ github.run_attempt }}", full)
        self.assertIn("if: always()", full)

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
