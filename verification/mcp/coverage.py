#!/usr/bin/env python3
"""Measure Codeweave's first-party MCP adapters on an immutable revision of the project.

Report every compiled CLI source, including test blocks. No missing file is counted as
covered; SDK internals are a different project. Requires the Rust llvm-tools component.
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

METRICS = ("lines", "branches", "regions", "functions")
ADAPTERS = {"rpc.rs", "catalog.rs", "http.rs", "bridge.rs"}
OBJECTS = {"codeweave", "spannercg", "codeweave_cli"}
RUSTC_WRAPPER = """#!/bin/sh
compiler=$1; shift
case " $* " in
  *" --crate-name codeweave_cli "*|*" --crate-name codeweave "*|*" --crate-name spannercg "*)
    exec "$compiler" "$@" -C instrument-coverage -C link-dead-code -Z coverage-options=branch ;;
  *) exec "$compiler" "$@" ;;
esac
"""


def text(*args, **kwargs):
    return subprocess.check_output(args, text=True, **kwargs).strip()


def clone(root, work, revision):
    subprocess.run(["git", "clone", "--quiet", "--local", "--no-hardlinks", "--no-checkout", root, work], check=True)
    subprocess.run(["git", "-C", work, "checkout", "--quiet", "--detach", revision], check=True)
    return text("git", "-C", work, "rev-parse", "HEAD")


def build_and_run(work, env):
    build = text(
        "cargo", "test", "--locked", "--offline", "-p", "spannercg", "--all-targets",
        "--no-run", "--message-format=json", cwd=work, env=env,
    )
    cases, binaries = set(), set()
    executable = None
    for line in build.splitlines():
        obj = json.loads(line)
        path = obj.get("executable")
        if not path:
            continue
        target = obj["target"]["name"]
        if obj["profile"]["test"]:
            cases.add(path)
        elif target == "codeweave":
            executable = path
        if target in OBJECTS:
            binaries.add(path)
    if not cases or not executable or not binaries:
        raise RuntimeError("no MCP test or binary built")
    for test in sorted(cases):
        subprocess.run([test], env=env, cwd=work, check=True, stdout=subprocess.DEVNULL, timeout=180)
    smoke = work / "crates/cli/tests/smoke_http.py"
    subprocess.run(["python3", smoke, executable], env=env, cwd=work, check=True, timeout=90)
    return sorted(binaries), len(cases)


def llvm_tools():
    host = next(line[6:] for line in text("rustc", "-vV").splitlines() if line.startswith("host: "))
    return Path(text("rustc", "--print", "sysroot")) / "lib/rustlib" / host / "bin"


def summarize(work, profiles, binaries, revision, cases):
    tools = llvm_tools()
    merged = profiles / "merged"
    inputs = profiles / "all-samples"
    raw = sorted(profiles.glob("*.profraw"))
    if not raw:
        raise RuntimeError("no LLVM profiles collected")
    inputs.write_text("".join(f"{p}\n" for p in raw))
    subprocess.run([tools / "llvm-profdata", "merge", "-sparse", "-f", inputs, "-o", merged], check=True)
    flags = ["--instr-profile=" + str(merged), binaries[0]]
    for binary in binaries[1:]:
        flags.extend(["-object", binary])
    files = json.loads(text(tools / "llvm-cov", "export", "--skip-expansions", *flags))["data"][0]["files"]
    src = work / "crates/cli/src"
    rows, gaps = {}, {}
    for file in files:
        path = Path(file["filename"])
        if not path.is_relative_to(src):
            continue
        name = str(path.relative_to(src))
        rows[name] = {key: {k:file["summary"][key][k] for k in ("covered","count")} for key in METRICS}
        if name in ADAPTERS | {"lib.rs", "dashboard.rs"}:
            shown = text(tools / "llvm-cov", "show", *flags, "--", path)
            gaps[name] = {
                "lines": [int(m.group(1)) for m in re.finditer(r"^\s*(\d+)\|\s*0\|", shown, re.M)],
                "branches": [row[:6] for row in file["branches"] if not row[4] or not row[5]],
            }
    if not ADAPTERS.issubset(rows):
        raise RuntimeError("an expected adapter was not instrumented")

    def total(names):
        return {key:{k:sum(rows[n][key][k] for n in names) for k in ("covered","count")} for key in METRICS}

    missing = sorted(str(f.relative_to(src)) for f in src.rglob("*.rs") if str(f.relative_to(src)) not in rows)
    result = {
        "scope": "Four first-party MCP modules (rpc, http, catalog, bridge); all compiled CLI source files reported separately. Rust tests in source files count. Not SDK internals or MC/DC.",
        "revision": revision,
        "instrumentation": "LLVM instrument-coverage + link-dead-code + coverage-options=branch; isolated checked-out revision, all CLI unit and integration targets, plus two-process JSON and SSE bridge",
        "objects":len(binaries), "rust_test_executables":cases,
        "totals_adapter":total(ADAPTERS), "totals_all_cli":total(rows),
        "files_not_instrumented":missing, "files":rows,
    }
    return result, gaps


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("root", "target", "output", "misses"):
        parser.add_argument("--"+name, type=Path, required=True)
    parser.add_argument("--revision", default="HEAD")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="codeweave-sdk-cov-") as tmp:
        tmp = Path(tmp)
        work = tmp/"checkout"
        revision = clone(args.root.resolve(), work, args.revision)
        profiles = tmp/"profiles"; profiles.mkdir()
        wrapper = tmp/"compiler"
        wrapper.write_text(RUSTC_WRAPPER); wrapper.chmod(0o700)
        env = dict(os.environ, RUSTC_WRAPPER=str(wrapper), CARGO_TARGET_DIR=str(args.target.resolve()),
                   RUSTC_BOOTSTRAP="1", LLVM_PROFILE_FILE=str(profiles/"%m-%p.profraw"))
        binaries, cases = build_and_run(work, env)
        result, gaps = summarize(work, profiles, binaries, revision, cases)
        args.output.write_text(json.dumps(result, indent=2)+"\n")
        args.misses.write_text(json.dumps(gaps, indent=2)+"\n")
        print(json.dumps(result["totals_adapter"], indent=2))


if __name__ == "__main__":
    main()
