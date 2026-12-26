"""Portable guards on release workflow routing; these tests do not start a hosted runner or Brew."""
from fnmatch import fnmatchcase
from pathlib import Path
import re
import json
import os
import shutil
import subprocess
import tempfile
import textwrap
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
    if name == "brew-packaged-candidate":
        exact = "github.event_name == 'push' && startsWith(github.ref, 'refs/heads/qa/binaries-brew-') && needs.verify.result == 'success'"
        if cond != exact:
            raise ValueError(f"unmodeled packaged Brew QA condition: {cond}")
        return event == "push" and ref.startswith("refs/heads/qa/binaries-brew-") and verify_success and not cancelled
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
    def test_linux_qa_copies_cargo_hardlink_before_smoke_and_archive(self):
        native=job(CANDIDATE,'native')
        snippet=re.search(r'^          native_binary=target/release/codeweave\n.*?^          fi$',native,re.S|re.M)
        self.assertIsNotNone(snippet)
        shell='set -euo pipefail\n'+textwrap.dedent(snippet.group(0))+'\nprintf "%s\\n" "$native_binary"\n'
        with tempfile.TemporaryDirectory() as work:
            work=Path(work).resolve();runner=work/'runner';runner.mkdir()
            built=work/'target/release/codeweave';built.parent.mkdir(parents=True)
            built.write_bytes(b'actual native fixture');built.chmod(0o755)
            alias=built.with_name('deps-entry');alias.hardlink_to(built)
            for qa in ('false','true'):
                env={**os.environ,'RUNNER_TEMP':str(runner),'LINUX_REFERENCE_QA':qa}
                result=subprocess.run(['bash','-c',shell],cwd=work,env=env,check=True,capture_output=True,text=True)
                selected=Path(result.stdout.strip())
                if qa=='false':
                    self.assertEqual(selected,Path('target/release/codeweave'))
                else:
                    self.assertEqual(selected,runner/'linux-qa-producer/codeweave')
                    self.assertEqual(selected.stat().st_nlink,1)
                    self.assertEqual(selected.read_bytes(),built.read_bytes())
                    self.assertNotEqual(selected.stat().st_ino,built.stat().st_ino)
                    self.assertTrue(os.access(selected,os.X_OK))
            refused=subprocess.run(['bash','-c',shell],cwd=work,env=env,capture_output=True,text=True)
            self.assertNotEqual(refused.returncode,0)  # Existing destination is never reused.
            shutil.rmtree(runner/'linux-qa-producer');built.unlink();built.symlink_to(alias)
            refused=subprocess.run(['bash','-c',shell],cwd=work,env=env,capture_output=True,text=True)
            self.assertNotEqual(refused.returncode,0)
            self.assertFalse((runner/'linux-qa-producer/codeweave').exists())
        self.assertIn('smoke_http.py "$native_binary"',native)
        self.assertIn('plugin_stdio.py "$native_binary"',native)
        self.assertIn('pack "$TAG" "$TARGET" "$native_binary"',native)
        self.assertIn('produce "$TAG" dist "$RUNNER_TEMP/linux-qa-producer/codeweave"',native)

    def test_reference_build_rejection_continues_one_source_only_attempt(self):
        full=job(CANDIDATE,'full-local-parity')
        self.assertEqual(full.count('python3 -B verification/quality/reference_build.py'),1)
        self.assertNotIn('npm run build',full)
        self.assertIn('--reference-build "$RUNNER_TEMP/reference-build.json" --reference-build-rc "$reference_build_rc"',full)
        self.assertIn('${{ runner.temp }}/reference-build.json',full)
        snippet=re.search(r'^          if python3 -B verification/quality/reference_build\.py .*?^          fi$',full,re.S|re.M)
        self.assertIsNotNone(snippet)
        # Execute precisely the workflow's branch, not the real build. A
        # returned error must reach the next command under the existing set -e.
        cmd='set -euo pipefail\n'+textwrap.dedent(snippet.group(0))+"\nprintf 'continued:%s\\n' \"$reference_build_rc\"\n"
        with tempfile.TemporaryDirectory() as work:
            work=Path(work);stub=work/'python3';stub.write_text('#!/bin/sh\nprintf "%s\\n" "$*" >> "$CALLS"\nexit "$BUILD_RC"\n');stub.chmod(0o700)
            calls=work/'calls'
            for rc in (0,1,7,143):
                with self.subTest(rc=rc):
                    if calls.exists():calls.unlink()
                    env=dict(os.environ,PATH=str(work)+':'+os.environ.get('PATH',''),RUNNER_TEMP=str(work),GITHUB_SHA='a'*40,GITHUB_RUN_ID='12',GITHUB_RUN_ATTEMPT='3',CALLS=str(calls),BUILD_RC=str(rc))
                    result=subprocess.run(['bash','-c',cmd],env=env,capture_output=True,text=True,check=True)
                    self.assertEqual(result.stdout.strip(),f'continued:{rc}')
                    entries=calls.read_text().splitlines();self.assertEqual(len(entries),1);self.assertIn('verification/quality/reference_build.py',entries[0])

    def test_scoped_and_full_routes(self):
        for event, ref, strict, stage, expect in [
            ("push", "refs/heads/qa/native-abc", False, False, (True, True, False)),
            ("push", "refs/heads/qa/binaries-abc", False, False, (True, False, False)),
            ("push", "refs/heads/qa/binaries-brew-abc", False, False, (True, False, False)),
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

    def test_packaged_brew_is_opt_in_and_never_qualifies_release(self):
        for event, ref, expected in [
            ("push","refs/heads/qa/binaries-brew-candidate",True),
            ("push","refs/heads/qa/binaries-candidate",False),
            ("push","refs/heads/qa/binaries-brew-candidate/nested",False),
            ("push","refs/heads/qa/native-candidate",False),
            ("push","refs/heads/qa/head-brew-candidate",False),
            ("push","refs/heads/qa/coverage-candidate",False),
            ("push","refs/heads/qa/reference-candidate",False),
            ("push","refs/tags/v1.2.3",False),
            ("workflow_dispatch","refs/heads/qa/binaries-brew-candidate",False),
        ]:
            with self.subTest(event=event, ref=ref):
                self.assertEqual(runs("brew-packaged-candidate",event,ref),expected)
        self.assertFalse(runs("brew-packaged-candidate","push","refs/heads/qa/binaries-brew-candidate",verify_success=False))
        self.assertFalse(runs("brew-packaged-candidate","push","refs/heads/qa/binaries-brew-candidate",cancelled=True))
        block=job(CANDIDATE,"brew-packaged-candidate")
        self.assertIn("needs: [verify]",block)
        self.assertIn("name: verified-native-candidates-"+ "$" +"{{ github.run_attempt }}",block)
        self.assertIn("name: packaged-brew-stamp-"+ "$" +"{{ github.run_attempt }}",block)
        self.assertIn('brew install "$tap"',block)
        self.assertIn('brew test "$tap"',block)
        self.assertIn("check-installed",block)
        self.assertNotIn("cargo build",block)
        self.assertNotIn("brew install --HEAD",block)
        self.assertNotIn("--ignore-dependencies",block)
        self.assertNotIn("continue-on-error",block)
        self.assertNotIn("contents: write",block)
        self.assertIn("needs: [verify, brew-native, coverage, source-truth, whole-bodies, full-local-parity, mutation]",job(CANDIDATE,"draft"))
        self.assertNotIn("brew-packaged-candidate",job(CANDIDATE,"draft"))
        self.assertNotIn("packaged-brew",STABLE)
        self.assertIn('brew install --HEAD zanedonovan/codeweave/codeweave',job(CANDIDATE,"brew-native"))

    def test_coverage_only_keeps_other_gates_and_evidence_independent(self):
        jobs = CANDIDATE.split("\njobs:\n", 1)[1]
        self.assertEqual(
            set(re.findall(r"^  ([\w-]+):$", jobs, re.M)),
            {"native", "brew-native", "verify", "brew-packaged-candidate", "coverage", "source-truth",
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
            ("push", "refs/heads/qa/binaries-brew-abc", False, False, (False, False, False, False)),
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
            self.assertIn("name: verified-linux-qa-candidate-${{ github.run_attempt }}", block)
            self.assertIn("if: ${{ always() && env.LINUX_REFERENCE_QA != 'true' }}", block)
            self.assertIn("if: ${{ always() && env.LINUX_REFERENCE_QA == 'true' }}", block)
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
        self.assertIn("name: qa-linux-full-local-parity-${{ github.run_attempt }}", full)
        self.assertIn("if: ${{ always() && env.LINUX_REFERENCE_QA != 'true' }}", full)
        self.assertIn("if: ${{ always() && env.LINUX_REFERENCE_QA == 'true' }}", full)

    def test_raw_reference_exit_record_survives_actions_errexit(self):
        # Execute the actual workflow body, never the real reference runner.
        # GitHub's named bash shell starts with -e even before its first line.
        step = job(CANDIDATE, "source-truth").split("        id: raw\n", 1)[1]
        step = step.split("      - name:", 1)[0]
        self.assertIn("shell: bash", step)
        body = textwrap.dedent(step.split("        run: |\n", 1)[1])
        bash = shutil.which("bash")
        self.assertIsNotNone(bash, "bash is required for the Actions shell regression")
        for rc in (0, 1, 2):
            with self.subTest(raw_exit=rc), tempfile.TemporaryDirectory(prefix="raw exit ") as directory:
                root = Path(directory)
                fake_bin = root / "fake bin"
                fake_bin.mkdir()
                fake = fake_bin / "python3"
                fake.write_text('#!/bin/sh\nprintf "raw fixture exit %s\\n" "$FIXTURE_RC"\nexit "$FIXTURE_RC"\n')
                fake.chmod(0o700)
                runner = root / "runner temp"
                evidence = runner / "reference-evidence"
                evidence.mkdir(parents=True)
                summary = root / "step summary"
                project = root / "source checkout"
                project.mkdir()
                env = {"PATH": str(fake_bin) + os.pathsep + os.defpath,
                       "RUNNER_TEMP": str(runner), "GITHUB_STEP_SUMMARY": str(summary),
                       "FIXTURE_RC": str(rc)}
                result = subprocess.run([bash, "--noprofile", "--norc", "-e", "-o", "pipefail", "-c", body],
                                        cwd=project, env=env, capture_output=True, text=True, timeout=15)
                self.assertEqual(result.returncode, rc, result.stderr)
                expected = f"raw fixture exit {rc}\n"
                self.assertEqual((evidence / "raw-inclusion.log").read_text(), expected)
                self.assertEqual(result.stdout, expected)
                self.assertEqual((evidence / "raw-exit-code").read_text(), f"{rc}\n")
                if rc == 0:
                    self.assertIn("Raw exact inclusion: PASS", summary.read_text())
                else:
                    self.assertIn(f"**FAIL** (exit {rc})", summary.read_text())

    def test_real_native_dependencies_and_test_boundaries(self):
        head=job(CANDIDATE,"brew-native")
        self.assertIn("matrix.host == 'Darwin-x86_64' && 240 || 90",head)
        hosts={"macos-15","macos-15-intel","ubuntu-24.04","ubuntu-24.04-arm"}
        for block in (head,job(STABLE,"brew-stable")):
            self.assertEqual(hosts,set(re.findall(r"runner: ([\w.-]+),",block)))
            self.assertNotIn("continue-on-error",block)
        native=job(CANDIDATE,"native")
        fast,full=self.native_matrices()
        self.assertEqual(hosts,{row["runner"] for row in full})
        self.assertEqual(4,len(full));self.assertEqual(fast,[{"runner":"ubuntu-24.04","target":"x86_64-unknown-linux-gnu"}])
        self.assertNotIn("continue-on-error",native)
        install='          brew install --HEAD zanedonovan/codeweave/codeweave\n'
        test='          brew test --HEAD zanedonovan/codeweave/codeweave\n'
        self.assertEqual(head.count(install),1);self.assertEqual(head.count(test),1)
        self.assertLess(head.index(install),head.index(test))
        for text in ("--ignore-dependencies","--force-bottle","--only-dependencies","--skip-post-install"):
            self.assertNotIn(text,head)
        self.assertIn('test "$(git rev-parse --verify "${rev}^{commit}")" = "$GITHUB_SHA"',head)
        self.assertIn('plugin_stdio.py "$keg/bin/codeweave"',head);self.assertIn('smoke_http.py "$keg/bin/codeweave"',head)
    def native_matrices(self):
        expr=re.search(r"^        include: (.+)$",job(CANDIDATE,"native"),re.M).group(1)
        prefix="${{ fromJSON(github.event_name == 'push' && startsWith(github.ref, 'refs/heads/qa/reference-linux-') && "
        self.assertTrue(expr.startswith(prefix) and expr.endswith(") }}"))
        parts=re.fullmatch(r"'(\[.*?\])' \|\| '(\[.*?\])'",expr[len(prefix):-4])
        self.assertIsNotNone(parts)
        return tuple(json.loads(x) for x in parts.groups())

    def test_linux_reference_qa_route_is_single_target_and_never_promoted(self):
        fast,full=self.native_matrices()
        self.assertIn("LINUX_REFERENCE_QA: ${{ github.event_name == 'push' && startsWith(github.ref, 'refs/heads/qa/reference-linux-') && 'true' || 'false' }}",CANDIDATE)
        for event,ref,expect in [('push','refs/heads/qa/reference-linux-fixture',1),('workflow_dispatch','refs/heads/qa/reference-linux-fixture',4),
                                 ('push','refs/heads/qa/reference-standard',4),('push','refs/heads/qa/native-fixture',4),('push','refs/tags/v1.2.3',4),
                                 ('push','refs/heads/qa/reference-linux-fixture/nested',0)]:
            selected=(fast if event=='push' and ref.startswith('refs/heads/qa/reference-linux-') else full) if runs('native',event,ref) else []
            self.assertEqual(len(selected),expect,(event,ref))
        native=job(CANDIDATE,'native');verify=job(CANDIDATE,'verify')
        self.assertEqual(native.count('cargo build --locked --release -p spannercg --bin codeweave'),1)
        self.assertIn('if: env.LINUX_REFERENCE_QA == \'true\'',native)
        self.assertIn('linux_qa_attempt.py produce "$TAG" dist "$RUNNER_TEMP/linux-qa-producer/codeweave"',native)
        self.assertIn('native-linux-qa-${{ github.run_attempt }}-${{ matrix.target }}',native)
        self.assertIn('linux_qa_attempt.py collect "$tag" "$RUNNER_TEMP/native-sets" dist',verify)
        self.assertIn('native_attempt.py "$tag" "$GITHUB_RUN_ATTEMPT"',verify)
        self.assertIn('verified-linux-qa-candidate-${{ github.run_attempt }}',verify)
        for name in ('source-truth','whole-bodies','full-local-parity'):
            block=job(CANDIDATE,name);self.assertEqual(block.count('linux_qa_attempt.py prepare'),1)
            self.assertIn('packaging/release.py verify',block)
            self.assertIn('if [[ "$LINUX_REFERENCE_QA" == true ]]; then',block)
        for name in ('whole-bodies','full-local-parity'):
            self.assertIn('qa_args=(--linux-qa)',job(CANDIDATE,name))
            self.assertIn('linux-qa.SHA256SUMS',job(CANDIDATE,name))
        self.assertNotIn('verified-linux-qa-candidate',job(CANDIDATE,'draft'))

    def test_no_qa_promotion(self):
        draft=job(CANDIDATE,"draft")
        self.assertRegex(draft,r"if: github.event_name == 'workflow_dispatch' && inputs.stage_draft && github.ref_type == 'tag'\n")
        self.assertIn("needs: [verify, brew-native, coverage, source-truth, whole-bodies, full-local-parity, mutation]",draft)
        self.assertNotIn("always()",draft)
        self.assertIn("needs: [native]",job(CANDIDATE,"verify"))
        self.assertEqual(CANDIDATE.count("contents: write"),1)
        self.assertIn("contents: write",draft)
