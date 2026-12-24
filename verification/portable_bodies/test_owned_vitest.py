"""Pure verifier-integrity controls. Not actual Vitest or process coverage."""
import copy
from dataclasses import replace
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from run import lane
from owned_vitest import (GuardedResult, OwnedVitestRunner, PRELOAD, RECEIPT_NAME,
                          RECEIPT_VAR, pin_file, read_receipt, validate_lifecycle)


def lifecycle(parent, binary, code=0):
    return {
        "status": "owned_service_closed", "mainPid": parent, "beforeExitCode": code,
        "beforeExit": "12", "beforeExitProcessCode": code, "stopCalled": True,
        "stopAt": "13", "processCodeAfter": code,
        "service": [{
            "pid": parent + 1, "parent": parent, "command": str(binary),
            "args": ["--service=0.21.5", "--ping"], "spawnCall": "10", "spawn": "11",
            "exit": {"code": 0, "signal": None, "at": "14"},
            "close": {"code": 0, "signal": None, "at": "15"},
        }],
    }


class OwnedVitestIntegrity(unittest.TestCase):
    def setUp(self):
        self.binary = Path("/fixture/esbuild")
        self.cp = subprocess.CompletedProcess(["node"], 0, b"report", b"")
        self.actual = GuardedResult(self.cp, 100, True, (), None)
        self.receipt = lifecycle(100, self.binary)

    def verify(self, receipt=None, actual=None):
        value = self.receipt if receipt is None else receipt
        return validate_lifecycle(json.dumps(value).encode(), self.binary,
                                  self.actual if actual is None else actual)

    def test_pass_and_failure_are_actual_unmodified_results(self):
        self.assertIs(self.verify(), self.cp)
        failed = subprocess.CompletedProcess(["node"], 1, b"assertion failed", b"")
        value = lifecycle(100, self.binary, 1)
        self.assertIs(self.verify(value, replace(self.actual, completed=failed)), failed)
        for stage in ("exit", "close"):
            value["service"][0][stage].update(code=None, signal="SIGTERM")
        self.assertIs(self.verify(value, replace(self.actual, completed=failed)), failed)

    def test_external_guard_never_waives_adoption_or_uncertain_drain(self):
        for changed in (
            replace(self.actual, adopted=({"pid": 7, "exit": 0},)),
            replace(self.actual, adopted=None),
            replace(self.actual, owned_drain=False),
            replace(self.actual, guard_failure="unknown"),
            replace(self.actual, leader_pid=True),
        ):
            with self.subTest(changed=changed), self.assertRaises(ValueError):
                self.verify(actual=changed)

    def test_wrong_parent_status_command_time_or_missing_close_reject(self):
        changes = (
            (("mainPid",), 101), (("beforeExitCode",), 1),
            (("processCodeAfter",), False), (("stopCalled",), False),
            (("service", 0, "parent"), 99), (("service", 0, "pid"), 100),
            (("service", 0, "command"), "/fixture/other"),
            (("service", 0, "args"), ["--service=0.21.4", "--ping"]),
            (("service", 0, "spawn"), "99"),
            (("service", 0, "close"), None),
            (("service", 0, "close", "code"), 1),
        )
        for path, replacement in changes:
            value = copy.deepcopy(self.receipt)
            cursor = value
            for key in path[:-1]:
                cursor = cursor[key]
            cursor[path[-1]] = replacement
            with self.subTest(path=path), self.assertRaises(ValueError):
                self.verify(value)
        value = copy.deepcopy(self.receipt)
        value["service"].append(copy.deepcopy(value["service"][0]))
        with self.assertRaises(ValueError):
            self.verify(value)

    def test_duplicate_key_missing_and_overgrown_receipt_refused(self):
        raw = json.dumps(self.receipt).encode()
        with self.assertRaises(ValueError):
            validate_lifecycle(raw[:-1] + b',"mainPid":100}', self.binary, self.actual)
        with self.assertRaises(ValueError):
            validate_lifecycle(b" " * 16_385, self.binary, self.actual)
        with tempfile.TemporaryDirectory() as directory:
            p = Path(directory).resolve() / RECEIPT_NAME
            with self.assertRaises(OSError):
                read_receipt(p)
            p.write_bytes(raw)
            p.chmod(0o644)
            with self.assertRaises(ValueError):
                read_receipt(p)
            p.chmod(0o600)
            self.assertEqual(read_receipt(p), raw)
            link = p.with_name("hardlink")
            link.hardlink_to(p)
            with self.assertRaises(ValueError):
                read_receipt(p)
            link.unlink()
            p.write_bytes(b"x" * 16_385)
            with self.assertRaises(ValueError):
                read_receipt(p)

    def test_exact_pins_and_platform_refusal(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            p = root / "binary"
            p.write_bytes(b"fixture")
            pin_file(p, hashlib.sha256(b"fixture").hexdigest())
            with self.assertRaises(ValueError):
                pin_file(p, "0" * 64)
            link = root / "link"
            link.symlink_to(p)
            with self.assertRaises(ValueError):
                pin_file(link, hashlib.sha256(b"fixture").hexdigest())
            runner = OwnedVitestRunner(upstream=root, node=p, node_sha256="0" * 64,
                                      execute=lambda *a, **k: self.fail("unexpected execution"),
                                      authenticate_inputs=lambda: "a" * 64)
            with patch("owned_vitest.platform.system", return_value="Darwin"):
                with self.assertRaises(ValueError):
                    runner.verify_pins()

    def test_callback_keeps_exact_arguments_and_returns_same_completed_process(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            upstream = root / "upstream"
            cwd = root / "lane"
            cwd.mkdir()
            node = root / "pinned-node"
            cli = upstream / "node_modules/vitest/vitest.mjs"
            argv = ["node", cli, "run", "--root", cwd, "--config",
                    cwd / "vitest.config.mjs", "--reporter=json", "--outputFile",
                    cwd / "result.json", "--testNamePattern", "^case$",
                    "__tests__/fixture.test.ts"]
            env = {"HOME": str(root), "LLVM_PROFILE_FILE": "/dev/null"}
            expected = [str(node), "--require", str(PRELOAD), *map(str, argv[1:])]
            cp = subprocess.CompletedProcess(expected, 1, b"actual assertion failure", b"")
            binary = upstream / "node_modules/@esbuild/linux-x64/bin/esbuild"

            def execute(actual_argv, **kwargs):
                self.assertEqual(actual_argv, expected)
                self.assertEqual(kwargs, {"cwd": cwd,
                    "env": {**env, RECEIPT_VAR: str(cwd / RECEIPT_NAME)},
                    "capture_output": True, "timeout": 240})
                (cwd / RECEIPT_NAME).write_text(json.dumps(lifecycle(100, binary, 1)))
                (cwd / RECEIPT_NAME).chmod(0o600)
                return GuardedResult(cp, 100, True, (), None)

            runner = OwnedVitestRunner(upstream=upstream, node=node, node_sha256="0" * 64,
                                      execute=execute, authenticate_inputs=lambda: "a" * 64)
            # Pure invocation test only; real pins are independently checked in
            # test_exact_pins and in the separately required actual controls.
            with patch.object(runner, "verify_pins"):
                self.assertIs(runner(argv, cwd=cwd, env=env, capture_output=True,
                                     timeout=240), cp)
                self.assertNotIn(RECEIPT_VAR, env)
                with self.assertRaises(ValueError):
                    runner(argv, cwd=cwd, env=env, capture_output=True, timeout=240)
                (cwd / RECEIPT_NAME).unlink()
                for key in ("NODE_OPTIONS", "ESBUILD_BINARY_PATH", "NODE_PATH",
                            "LD_PRELOAD", "LD_AUDIT", "LD_LIBRARY_PATH"):
                    with self.subTest(key=key), self.assertRaises(ValueError):
                        runner(argv, cwd=cwd, env={**env, key: "unexpected"},
                               capture_output=True, timeout=240)
                with patch.object(runner, "authenticate_inputs", side_effect=["a" * 64, "b" * 64]):
                    with self.assertRaisesRegex(ValueError, "changed authenticated"):
                        runner(argv, cwd=cwd, env=env, capture_output=True, timeout=240)
                (cwd / RECEIPT_NAME).unlink()
                with self.assertRaises(ValueError):
                    runner([*argv, "--watch"], cwd=cwd, env=env,
                           capture_output=True, timeout=240)

    def test_optional_lane_callback_keeps_default_contract(self):
        # Pure harness control: an authored reporter fixture, never actual
        # original/native execution or parity evidence.
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            upstream = root / "upstream"
            upstream.mkdir()
            (upstream / "src").mkdir()
            (upstream / "node_modules").mkdir()
            pinned = {"fixture": b"// synthetic harness-only input"}
            calls = []

            def execute(argv, **kwargs):
                cwd = kwargs["cwd"]
                self.assertEqual(argv[:3], ["node", upstream / "node_modules/vitest/vitest.mjs", "run"])
                self.assertEqual((cwd / "__tests__/fixture.test.ts").read_bytes(), pinned["fixture"])
                self.assertEqual((cwd / "assertions.mjs").read_text(),
                    "import {beforeEach,expect} from 'vitest';beforeEach(()=>{expect.hasAssertions()});")
                config = json.loads((cwd / "vitest.config.mjs").read_text().removeprefix("export default "))
                self.assertEqual(config["resolve"]["alias"], [])
                self.assertTrue(kwargs["capture_output"])
                self.assertEqual(kwargs["timeout"], 240)
                report = {
                    "success": True, "numPassedTests": 1, "numFailedTests": 0,
                    "testResults": [{"name": "fixture.test.ts", "status": "passed",
                                     "assertionResults": [{"fullName": "case", "status": "passed"}]}],
                }
                (cwd / "result.json").write_text(json.dumps(report))
                calls.append(config)
                return subprocess.CompletedProcess(argv, 0, b"", b"")

            opts = {"pattern": "^case$", "expected_count": 1, "require_assertions": True}
            with patch("run.subprocess.run", side_effect=execute):
                default = lane(root / "default", upstream, root / "probe",
                               False, pinned, **opts)
            with patch("run.subprocess.run", side_effect=AssertionError("default invoked")):
                explicit = lane(root / "explicit", upstream, root / "probe",
                                False, pinned, vitest_runner=execute, **opts)
            self.assertEqual(default, explicit)
            self.assertEqual(len(calls), 2)
            self.assertEqual(calls[0], calls[1])


if __name__ == "__main__":
    unittest.main()
