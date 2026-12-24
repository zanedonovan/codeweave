"""Optional, verification-only pinned Vitest service lifecycle adapter.

The supplied executor, not this module, must independently supervise the
actual direct process and its descendants. No product runtime or host process
supervisor is installed. Unknown adoption is always a refusal.
"""
from dataclasses import dataclass
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import stat
import subprocess
from typing import Callable

HERE = Path(__file__).resolve().parent
PRELOAD = HERE / "owned_esbuild.cjs"
PRELOAD_SHA256 = "94191f177a45cca6fa6015c06f75187993e6ce5ebbfcbf30ae35b45b2d653198"
PINS = {
    "vitest/vitest.mjs": "39db22f579acf5639bbb17a261408debbde03f4692c0c439e77e7f13aeba74d6",
    "vitest/dist/chunks/cac.CB_9Zo9Q.js": "8481a51dbcf8c959b967c215620fc14bc4ef782aeef927dcab8671a9ab0d165f",
    "vitest/dist/chunks/cli-api.DqsSTaIi.js": "46b1b0faedd7050c3e3132eae84f1803f05a046fe1aecf7a6d09f0ab86f11d5b",
    "esbuild/lib/main.js": "ac0772cb9176e4dd1d896be746b82edff699103940c8535a286493cecb69bdee",
    "@esbuild/linux-x64/bin/esbuild": "b567f467fdac92c606717c86ea5cd1d6c30145c616776c0f2ff5429ad48586ba",
}
RECEIPT_NAME = "esbuild-lifecycle.json"
RECEIPT_VAR = "CW_LIFECYCLE_RECEIPT"


@dataclass(frozen=True)
class GuardedResult:
    """Actual executor output, including its independent ownership observation."""

    completed: subprocess.CompletedProcess
    leader_pid: int
    owned_drain: bool
    adopted: tuple
    guard_failure: str | None


def require(condition, message):
    if not condition:
        raise ValueError(message)


def canonical_regular(path: Path):
    require(path.is_absolute() and path.resolve(strict=True) == path,
            "noncanonical runtime path")
    require(stat.S_ISREG(path.lstat().st_mode), "nonregular runtime path")


def identity(info):
    return (info.st_dev, info.st_ino, info.st_size, info.st_mode, info.st_nlink,
            info.st_mtime_ns, info.st_ctime_ns)


def pin_file(path: Path, expected: str):
    canonical_regular(path)
    require(re.fullmatch(r"[a-f0-9]{64}", expected) is not None, "invalid runtime digest")
    named = identity(path.lstat())
    with os.fdopen(os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK), "rb") as stream:
        held = os.fstat(stream.fileno())
        require(stat.S_ISREG(held.st_mode) and identity(held) == named, "changed runtime path")
        actual = hashlib.file_digest(stream, "sha256").hexdigest()
        require(identity(os.fstat(stream.fileno())) == identity(path.lstat()) == named,
                "changed runtime bytes")
    require(actual == expected, "runtime digest mismatch")


def read_receipt(path: Path):
    canonical_regular(path)
    with os.fdopen(os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK), "rb") as stream:
        held = os.fstat(stream.fileno())
        require(stat.S_ISREG(held.st_mode) and stat.S_IMODE(held.st_mode) == 0o600
                and held.st_nlink == 1 and held.st_uid == os.getuid()
                and 0 < held.st_size <= 16_384, "unexpected lifecycle receipt identity or extent")
        raw = stream.read(16_385)
        require(len(raw) == held.st_size and identity(os.fstat(stream.fileno())) == identity(held)
                and identity(path.lstat()) == identity(held), "changed lifecycle receipt")
    return raw


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, "duplicate lifecycle receipt key")
        result[key] = value
    return result


def positive_int(value):
    return type(value) is int and value > 0


def monotonic(value):
    require(isinstance(value, str) and re.fullmatch(r"[0-9]{1,30}", value),
            "invalid lifecycle timestamp")
    return int(value)


def validate_lifecycle(raw: bytes, binary: Path, actual: GuardedResult):
    """Check exact same-parent observed service and strict external custody.

    Return the actual original CompletedProcess unchanged. This check is not
    an independent host guard and cannot qualify an unobserved execution.
    """
    require(actual.owned_drain is True and isinstance(actual.adopted, tuple) and not actual.adopted
            and actual.guard_failure is None and positive_int(actual.leader_pid),
            "external process ownership not qualified")
    cp = actual.completed
    require(type(cp.returncode) is int and cp.returncode in (0, 1)
            and isinstance(cp.stdout, bytes) and isinstance(cp.stderr, bytes),
            "invalid actual Vitest outcome")
    require(isinstance(raw, bytes) and 0 < len(raw) <= 16_384, "unexpected lifecycle receipt extent")
    try:
        data = json.loads(raw, object_pairs_hook=unique_object)
    except (ValueError, UnicodeError) as error:
        raise ValueError("invalid lifecycle receipt") from error
    require(isinstance(data, dict) and set(data) == {
        "status", "mainPid", "beforeExitCode", "beforeExit", "beforeExitProcessCode",
        "service", "stopCalled", "stopAt", "processCodeAfter",
    }, "incomplete lifecycle receipt")
    require(data["status"] == "owned_service_closed" and data["stopCalled"] is True
            and type(data["mainPid"]) is int and data["mainPid"] == actual.leader_pid
            and type(data["beforeExitCode"]) is int and data["beforeExitCode"] == cp.returncode,
            "wrong actual service parent or status")
    before, after = data["beforeExitProcessCode"], data["processCodeAfter"]
    require(before == after and type(before) is type(after) and (before is None or type(before) is int)
            and before in ((None, 0) if cp.returncode == 0 else (1,)),
            "changed Vitest process exit status")
    require(isinstance(data["service"], list) and len(data["service"]) == 1,
            "ambiguous observed service")
    service = data["service"][0]
    require(isinstance(service, dict) and set(service) == {
        "pid", "parent", "command", "args", "spawnCall", "spawn", "exit", "close",
    }, "incomplete service observation")
    require(positive_int(service["pid"]) and service["pid"] != actual.leader_pid
            and type(service["parent"]) is int and service["parent"] == actual.leader_pid
            and service["command"] == str(binary)
            and service["args"] == ["--service=0.21.5", "--ping"],
            "unverified service invocation")
    exited, closed = service["exit"], service["close"]
    require(all(isinstance(x, dict) and set(x) == {"code", "signal", "at"}
                for x in (exited, closed)), "missing actual service exit or close")
    outcome = (exited["code"], exited["signal"])
    require((outcome == (0, None) and type(exited["code"]) is int)
            or outcome == (None, "SIGTERM"), "unexpected service exit")
    require(outcome == (closed["code"], closed["signal"])
            and type(exited["code"]) is type(closed["code"]),
            "service exit/close disagree")
    times = list(map(monotonic, [service["spawnCall"], service["spawn"],
                                data["beforeExit"], data["stopAt"],
                                exited["at"], closed["at"]]))
    require(times == sorted(times) and times[0] < times[-1], "unordered service lifecycle")
    return cp


class OwnedVitestRunner:
    """Callable for lane(..., vitest_runner=...), using an actual guarded executor.

    An explicit Node digest supplied by the verifier is required. The installed
    Linux x64 package bytes are pinned here; unsupported inputs fail closed.
    The caller must independently authenticate the complete pinned source and
    dependency inventory before and after each run via authenticate_inputs. The
    receipt remains in the caller's lane directory for verification/custody.
    """

    def __init__(self, *, upstream: Path, node: Path, node_sha256: str,
                 execute: Callable[..., GuardedResult],
                 authenticate_inputs: Callable[[], str]):
        self.upstream = upstream
        self.node = node
        self.node_sha256 = node_sha256
        self.execute = execute
        self.authenticate_inputs = authenticate_inputs
        self.modules = upstream / "node_modules"
        self.vitest = self.modules / "vitest/vitest.mjs"
        self.binary = self.modules / "@esbuild/linux-x64/bin/esbuild"

    def verify_pins(self):
        require(platform.system() == "Linux" and platform.machine() == "x86_64",
                "unsupported pinned esbuild platform")
        pin_file(self.node, self.node_sha256)
        pin_file(PRELOAD, PRELOAD_SHA256)
        require(os.access(self.node, os.X_OK), "Node not executable")
        for relative, digest in PINS.items():
            pin_file(self.modules / relative, digest)

    def __call__(self, argv, *, cwd, env, capture_output, timeout):
        input_identity = self.authenticate_inputs()
        require(isinstance(input_identity, str) and re.fullmatch(r"[a-f0-9]{64}", input_identity),
                "complete authenticated source/dependency inventory required")
        self.verify_pins()
        argv = [os.fspath(x) for x in argv]
        require(argv[:3] == ["node", str(self.vitest), "run"],
                "unexpected Vitest invocation")
        require(capture_output is True and 0 < timeout <= 240,
                "unexpected capture or timeout")
        cwd = Path(cwd)
        require(cwd.is_absolute() and cwd.resolve(strict=True) == cwd and cwd.is_dir(),
                "invalid Vitest lane directory")
        require(len(argv) >= 13 and argv[3:11] == [
            "--root", str(cwd), "--config", str(cwd / "vitest.config.mjs"),
            "--reporter=json", "--outputFile", str(cwd / "result.json"),
            "--testNamePattern",
        ] and bool(argv[11]), "unexpected portable lane arguments")
        bodies = argv[12:]
        require(bool(bodies) and len(set(bodies)) == len(bodies)
                and all(Path(body).parts[:1] == ("__tests__",)
                        and ".." not in Path(body).parts and body.endswith(".test.ts")
                        for body in bodies),
                "unexpected portable test bodies")
        receipt = cwd / RECEIPT_NAME
        require(not receipt.exists() and not receipt.is_symlink(),
                "lifecycle receipt already exists")
        require(not {"NODE_OPTIONS", "ESBUILD_BINARY_PATH", "NODE_PATH", "LD_PRELOAD",
                     "LD_AUDIT", "LD_LIBRARY_PATH", RECEIPT_VAR}.intersection(env),
                "unexpected runtime override")
        actual_argv = [str(self.node), "--require", str(PRELOAD), *argv[1:]]
        actual = self.execute(actual_argv, cwd=cwd,
                              env={**env, RECEIPT_VAR: str(receipt)},
                              capture_output=capture_output, timeout=timeout)
        require([os.fspath(x) for x in actual.completed.args] == actual_argv,
                "guard returned a different actual invocation")
        self.verify_pins()
        require(self.authenticate_inputs() == input_identity,
                "changed authenticated source/dependency inventory")
        return validate_lifecycle(read_receipt(receipt), self.binary, actual)
