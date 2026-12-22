#!/usr/bin/env python3
"""Check that the Linux CLI indexes and queries under a socket-denying sandbox.

The verifier needs libseccomp and Python 3.11+. The product never loads either.
"""
import argparse
import ctypes
from ctypes.util import find_library
import errno
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

BLOCKED = ("socket", "socketpair", "connect", "io_uring_setup")
SCMP_ACT_ALLOW = 0x7FFF0000
SCMP_ACT_ERRNO = 0x00050000
SOCKET_CONTROL = """
import errno, socket
try:
    socket.socket(socket.AF_INET, socket.SOCK_STREAM)
except OSError as error:
    print(error.errno)
    assert error.errno == errno.EACCES
else:
    raise SystemExit("socket-denying filter inactive")
"""


def child_sandbox():
    """Initialize in the single-threaded parent; install rules in each child before exec."""
    library = find_library("seccomp")
    if not library:
        raise RuntimeError("Linux libseccomp is required for this verification")
    lib = ctypes.CDLL(library, use_errno=True)
    lib.seccomp_init.argtypes = [ctypes.c_uint32]
    lib.seccomp_init.restype = ctypes.c_void_p
    lib.seccomp_syscall_resolve_name.argtypes = [ctypes.c_char_p]
    lib.seccomp_syscall_resolve_name.restype = ctypes.c_int
    lib.seccomp_rule_add.argtypes = [ctypes.c_void_p, ctypes.c_uint32, ctypes.c_int, ctypes.c_uint]
    lib.seccomp_load.argtypes = [ctypes.c_void_p]
    lib.seccomp_release.argtypes = [ctypes.c_void_p]
    numbers = [lib.seccomp_syscall_resolve_name(k.encode()) for k in BLOCKED]
    if min(numbers) < 0:
        raise RuntimeError("libseccomp cannot resolve every required syscall on this architecture")

    def forbid():
        context = lib.seccomp_init(SCMP_ACT_ALLOW)
        if not context:
            os._exit(79)
        for nr in numbers:
            if lib.seccomp_rule_add(context, SCMP_ACT_ERRNO | errno.EACCES, nr, 0) != 0:
                os._exit(78)
        if lib.seccomp_load(context) != 0:
            os._exit(77)
        lib.seccomp_release(context)
    return forbid


def verify(binary, work):
    home = work / "home"
    home.mkdir()
    source = work / "src"
    source.mkdir()
    env = {"HOME": str(home), "XDG_CONFIG_HOME": str(home), "PATH": "/no-external-programs", "LC_ALL": "C"}
    restrict = child_sandbox()

    def run(*cmd):
        return subprocess.check_output(cmd, cwd=work, env=env, stderr=subprocess.PIPE, timeout=45,
                                       preexec_fn=restrict, text=True, close_fds=True)

    def cli(*args):
        return json.loads(run(binary, "--db", work / "local.sqlite", "--repo", "isolated", *args))

    control = int(run(sys.executable, "-c", SOCKET_CONTROL).strip())
    assert control == errno.EACCES
    (source / "calc.py").write_text("def cents():\n    return 17\n\ndef total():\n    return cents()\n")
    indexed = cli("index", source, "--store-source")
    assert indexed["published"] and indexed["files"] == 1
    shutil.rmtree(source)
    [hit] = cli("code-search", "return cents()")["matches"]
    assert (hit["file"], hit["line"], hit["snippet"].strip()) == ("calc.py", 5, "return cents()")
    call = cli("callees", "total")
    root, [target], [edge] = call["root"], call["nodes"], call["edges"]
    assert (root["name"], root["filePath"]) == ("total", "calc.py")
    assert (target["filePath"], target["name"], target["kind"]) == ("calc.py", "cents", "function")
    assert (edge["from"]["id"], edge["kind"], edge["to"]["id"], edge["line"]) == (root["id"], "calls", target["id"], 5)
    with binary.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    return {
        "binary_sha256": digest, "platform": f"{os.uname().sysname} {os.uname().machine}",
        "validation": "Linux public CLI processes with empty HOME and no cloud credentials or external programs on PATH. Kernel denies listed calls; independent control gets EACCES on socket(AF_INET). Local checkout removed before both queries. Not an HTTP, agent-network, or all-subcommand assertion.",
        "blocked_syscalls": list(BLOCKED), "inherited_environment_names": sorted(env), "positive_control_errno": control,
        "graph_files": indexed["files"], "durable_call_query": call, "source_search_after_checkout_removed": [hit],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("output", type=Path)
    opt = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        result = verify(opt.binary.resolve(), Path(work))
    opt.output.write_text(json.dumps(result, indent=2) + "\n")
    print("Verified local-only indexing, durable callee resolution and retained literal after source removed.")


if __name__ == "__main__":
    main()
