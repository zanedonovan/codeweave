#!/usr/bin/env python3
"""Pair both real indexers on every static original C/OTP dispatch test fixture."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

QUALITY = Path(__file__).resolve().parents[3] / "verification" / "quality"
sys.path.insert(0, str(QUALITY))
from framework_matrix import PIN, read  # shared natural endpoint identity

FAMILIES = {
    "erlang-behaviour-synthesizer.test.ts": ("erlang-behaviour", 3),
    "c-fnptr-synthesizer.test.ts": ("fn-pointer-dispatch", 14),
}


def measure(case, up, exe):
    family = FAMILIES[case["suite"]][0]
    row = {k: case[k] for k in ("suite", "test")}
    with tempfile.TemporaryDirectory() as work:
        w = Path(work)
        home, src = w / "home", w / "src"
        home.mkdir()
        src.mkdir()
        row["inputs"] = {}
        for name, body in case["files"].items():
            f = src / name
            f.parent.mkdir(exist_ok=True, parents=True)
            data = body.encode()
            f.write_bytes(data)
            row["inputs"][name] = hashlib.sha256(data).hexdigest()
        env = dict(os.environ, HOME=str(home), XDG_CONFIG_HOME=str(home),
                   SPANNERCG_NO_DAEMON="1", SPANNERCG_WORKERS="1", SPANNERCG_KERNEL="0")
        db = w / "rust.sqlite"
        for key, command in (
            ("port", [exe, "--db", db, "--repo", "r", "index", src]),
            ("reference", ["node", up / "dist/bin/codegraph.js", "index", src, "--quiet"]),
        ):
            try:
                result = subprocess.run(command, env=env, capture_output=True, timeout=60)
                row[key] = "indexed" if result.returncode == 0 else f"failed ({result.returncode})"
                if result.returncode:
                    row[key+"_error"] = result.stderr.decode(errors="replace").replace(str(w), "$TMP")[-450:].strip()
            except subprocess.TimeoutExpired:
                row[key] = "timeout"
        if row["reference"] != "indexed":
            raise RuntimeError(f"reference unavailable: {row}")
        expected = read(src / ".spannercg/spannercg.db", False)[1].get(family, set())
        row["expected"] = len(expected)
        if row["port"] == "indexed":
            got = read(db, True)[1].get(family, set())
            row.update(exact=len(expected & got), missing=sorted(expected - got), extras=sorted(got - expected))
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--upstream", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    up = args.upstream.resolve()
    if subprocess.check_output(["git", "-C", up, "rev-parse", "HEAD"], text=True).strip() != PIN:
        raise ValueError(f"expected original {PIN}")
    cases = json.loads(subprocess.check_output(
        ["node", QUALITY/"original_fixtures.cjs", up, "--all-static"]))
    with tempfile.TemporaryDirectory() as frozen:
        # A concurrent workspace rebuild cannot silently change the measured executable.
        exe = Path(frozen)/"codeweave"
        shutil.copy2(args.binary, exe)
        with exe.open("rb") as f:
            binary_sha = hashlib.file_digest(f, "sha256").hexdigest()
        rows = [measure(c, up, exe) for c in cases if c["suite"] in FAMILIES]
    summary = {}
    for suite, (_, count) in FAMILIES.items():
        local = [r for r in rows if r["suite"] == suite]
        if len(local) != count:
            raise RuntimeError(f"{suite}: expected {count} source projects, hydrated {len(local)}")
        indexed = [r for r in local if r["port"] == "indexed"]
        summary[suite] = dict(fixtures=count, port_indexed=len(indexed),
                              expected=sum(r["expected"] for r in local),
                              exact=sum(r["exact"] for r in indexed),
                              extras_across_indexed=sum(len(r["extras"]) for r in indexed))
    data = {"reference": PIN, "binary_sha256": binary_sha,
            "method": "Both real local CLIs on separate temporary projects, using the exact literal file writes in 17 pinned original test cases. Compare same-family synthesized edges by both natural endpoints (path, kind, name, start/end line) and edge kind; not location/evidence metadata, syntax coverage, or production performance. Reference edges on a failed port index remain in the denominator; no claims about false positives on a failed index. No fixture/test code executed.",
            "not_hydrated": ["c-fnptr reports a monotonic within-pass progress fraction over its file sweeps: fixture names/content generated in a runtime loop, not a literal project or graph assertion."],
            "summary": summary, "cases": rows}
    args.output.write_text(json.dumps(data, indent=2)+"\n")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
