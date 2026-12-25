"""The public CI failure receipt contains only bounded, allowlisted facts."""
import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

ENTRY = Path(__file__).resolve().parents[1] / "verification/quality/coverage.py"
SPEC = importlib.util.spec_from_file_location("coverage_failure", ENTRY)
RUNNER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(RUNNER)


class CoverageFailure(unittest.TestCase):
    def test_receipt_retains_exact_failure_facts_not_arbitrary_stdout(self):
        secret = "PRIVATE_PAYLOAD_DO_NOT_EXPORT"
        name = "git_hook_binding::installed_git_hooks_refuse_shared_worktree_events_without_breaking_git_then_recover"
        body = (
            f'test {name} ... FAILED\n'
            f'---- {name} stdout ----\n'
            f"thread '{name}' (123) panicked at crates/cli/tests/lifecycle/git_hook_binding.rs:530:5:\n"
            f"fatal: checkout contains modified or untracked files: {secret}\n"
            f'env={secret}\n'
            f'test {secret} ... FAILED arbitrary trailer\n'
            f'test {secret} ... FAILED\n'
            f'---- {secret} stdout ----\n'
            f"thread '{secret}' (123) panicked at crates/{secret}.rs:1:1:\n"
            f"thread '{name}' (123) panicked at crates/{secret}.rs:1:1:\n"
            'test result: FAILED. 12 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.26s\n'
        ).encode()
        with tempfile.TemporaryDirectory() as work:
            log = Path(work) / "build.jsonl"
            log.write_bytes(body)
            result = RUNNER.cargo_failure_diagnostic(log, 101)
            self.assertNotIn(secret, json.dumps(result))
            self.assertEqual(result["cargo_actual_rc"], 101)
            self.assertEqual(result["build_log_sha256"], hashlib.sha256(body).hexdigest())
            self.assertEqual(result["build_log_bytes"], len(body))
            self.assertFalse(result["tail_truncated"])
            self.assertFalse(result["item_limit_reached"])
            self.assertEqual(result["failed_tests"], [name])
            self.assertEqual(result["unknown_failure_records"], 4)
            self.assertEqual(result["failure_classes"], ["git-worktree-not-clean"])
            self.assertEqual(result["panic_locations"], [{
                "test": name, "file": "crates/cli/tests/lifecycle/git_hook_binding.rs",
                "line": 530, "column": 5,
            }])
            self.assertEqual(result["test_result"][0]["failed"], 1)
            with self.assertRaises(ValueError):
                RUNNER.cargo_failure_diagnostic(log, 0)

    def test_large_log_and_many_failures_report_bounds(self):
        secret = b"PRIVATE_OVERSIZED_PAYLOAD"
        name = "git_hook_binding::installed_git_hooks_refuse_shared_worktree_events_without_breaking_git_then_recover"
        body = (secret * RUNNER.FAILURE_TAIL_BYTES) + b"\n" + b"".join(
            f"thread '{name}' (123) panicked at crates/cli/tests/lifecycle/git_hook_binding.rs:{i + 1}:1:\n".encode()
            for i in range(RUNNER.FAILURE_ITEMS + 10)
        )
        with tempfile.TemporaryDirectory() as work:
            log = Path(work) / "build.jsonl"
            log.write_bytes(body)
            result = RUNNER.cargo_failure_diagnostic(log, 101)
            self.assertTrue(result["tail_truncated"])
            self.assertTrue(result["item_limit_reached"])
            self.assertEqual(len(result["panic_locations"]), RUNNER.FAILURE_ITEMS)
            self.assertEqual(result["cargo_actual_rc"], 101)
            self.assertNotIn(secret.decode(), json.dumps(result))
