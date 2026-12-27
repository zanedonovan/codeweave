"""Verify exact compiler dependency cache routing, not hosted CI results."""
import os
from pathlib import Path
import re
import subprocess
import tempfile
import textwrap
import unittest

from test_native_lanes import CANDIDATE, ROOT, job

SEED = (ROOT / ".github/workflows/scala-compiler-cache.yml").read_text()
PIN = "caa296126883cff596d87d8935842f9db880ef25"
KEY = "codeweave-scala-compiler-jars-v1-${{ runner.os }}-${{ hashFiles('verification/scala_php_factory/compiler-jars.json') }}"
PATH = "${{ runner.temp }}/scala-compiler-cache"


def command(step, workflow):
    portion = workflow.split("      - name: " + step + "\n", 1)[1]
    script = re.search(r"^        run: \|\n((?:^          .*\n)+)", portion, re.M)
    if script is None:
        raise ValueError("missing exact workflow shell block: " + step)
    return textwrap.dedent(script.group(1))


class ScalaCompilerCacheWorkflow(unittest.TestCase):
    def test_scoped_default_branch_seed_and_restore_only_consumers(self):
        body = job(CANDIDATE, "whole-bodies")
        for action in (f"actions/cache/restore@{PIN}", f"actions/cache/save@{PIN}"):
            self.assertEqual(SEED.count(action), 1)
        self.assertEqual(body.count(f"actions/cache/restore@{PIN}"), 1)
        self.assertNotIn("actions/cache/save@", CANDIDATE)
        self.assertEqual(SEED.count("key: " + KEY), 2)
        self.assertEqual(body.count("key: " + KEY), 1)
        self.assertEqual(SEED.count("path: " + PATH), 2)
        self.assertEqual(body.count("path: " + PATH), 1)
        self.assertNotIn("restore-keys", SEED + body)
        self.assertIn("branches: [main]", SEED)
        self.assertIn("if: github.ref == 'refs/heads/main'", SEED)
        self.assertNotIn("pull_request", SEED)
        self.assertIn("contents: read", SEED)
        self.assertIn("persist-credentials: false", SEED)
        self.assertIn("if: ${{ success() && steps.scala-compiler-cache.outputs.cache-hit != 'true' }}", SEED)
        self.assertLess(SEED.index('fetch_scala_compilers.py --verify "$cache"'),
                        SEED.index("actions/cache/save@"))
        prepare = body.index("Prepare fresh job-local verified Scala compiler dependencies")
        self.assertLess(prepare, body.index("npm ci"))
        self.assertLess(prepare, body.index("cargo build"))
        self.assertEqual(body.count("--scala-jars \"$RUNNER_TEMP/scala-compilers\""), 1)
        self.assertNotIn('fetch_scala_compilers.py "$RUNNER_TEMP/scala-compilers"', body)

    def run_step(self, script, *, hit, restored, helper_rc=0):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work).resolve()
            bin_dir = root / "bin"
            bin_dir.mkdir()
            cache = root / "scala-compiler-cache"
            if restored == "dir":
                cache.mkdir()
            elif restored == "symlink":
                cache.symlink_to(root / "absent", target_is_directory=True)
            calls = root / "calls"
            git = bin_dir / "git"
            git.write_text('#!/bin/sh\nprintf "%s\\n" "$GITHUB_SHA"\n')
            helper = bin_dir / "python3"
            helper.write_text('#!/bin/sh\nprintf "%s\\n" "$*" >> "$CALLS"\nexit "$HELPER_RC"\n')
            for entry in (git, helper):
                entry.chmod(0o700)
            result = subprocess.run(["bash", "-c", script], cwd=root,
                env=dict(os.environ, PATH=str(bin_dir) + ":" + os.environ.get("PATH", ""),
                         GITHUB_SHA="a"*40, SCALA_CACHE_HIT=hit, RUNNER_TEMP=str(root),
                         CALLS=str(calls), HELPER_RC=str(helper_rc)), capture_output=True, timeout=15)
            return result.returncode, [
                line.replace(str(root), "<temp>") for line in calls.read_text().splitlines()
            ] if calls.exists() else []

    def test_consumer_exact_hit_copy_and_miss_fetch_no_invalid_fallback(self):
        script = command("Prepare fresh job-local verified Scala compiler dependencies",
                         job(CANDIDATE, "whole-bodies"))
        fetch = "-B verification/quality/fetch_scala_compilers.py <temp>/scala-compilers"
        copy = "-B verification/quality/fetch_scala_compilers.py --copy-from <temp>/scala-compiler-cache <temp>/scala-compilers"
        for hit, restored, helper_rc, want_rc, want_calls in (
            ("true", "dir", 0, 0, [copy]),
            ("true", "dir", 7, 7, [copy]),
            ("", "absent", 0, 0, [fetch]),
            ("false", "absent", 0, 0, [fetch]),
            ("", "dir", 0, 1, []),
            ("false", "dir", 0, 1, []),
            ("false", "symlink", 0, 1, []),
            ("unexpected", "absent", 0, 1, []),
        ):
            with self.subTest(hit=hit, restored=restored, helper_rc=helper_rc):
                self.assertEqual(self.run_step(script, hit=hit, restored=restored, helper_rc=helper_rc),
                                 (want_rc, want_calls))

    def test_seed_validates_even_exact_hit_and_rejects_partial_material(self):
        script = command("Verify the complete dependency inventory before any save", SEED)
        fetch = "-B verification/quality/fetch_scala_compilers.py <temp>/scala-compiler-cache"
        verify = "-B verification/quality/fetch_scala_compilers.py --verify <temp>/scala-compiler-cache"
        for hit, restored, helper_rc, want_rc, want_calls in (
            ("true", "dir", 0, 0, [verify]),
            ("true", "dir", 8, 8, [verify]),
            ("", "absent", 0, 0, [fetch, verify]),
            ("false", "absent", 9, 9, [fetch]),
            ("false", "dir", 0, 1, []),
            ("", "symlink", 0, 1, []),
            ("unexpected", "absent", 0, 1, []),
        ):
            with self.subTest(hit=hit, restored=restored, helper_rc=helper_rc):
                self.assertEqual(self.run_step(script, hit=hit, restored=restored, helper_rc=helper_rc),
                                 (want_rc, want_calls))


if __name__ == "__main__":
    unittest.main()
