#!/usr/bin/env python3
"""Measure a supplied public CLI against a prebuilt local pinned reference; never install or publish."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys

from check_reference import PIN

HERE = Path(__file__).resolve().parent


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--upstream", type=Path, required=True,
                        help="local original at the pinned revision with JS dist/ and dependencies built")
    parser.add_argument("--out", type=Path, required=True, help="new directory for candidate evidence")
    opt = parser.parse_args()
    binary, original, out = (p.resolve() for p in (opt.binary, opt.upstream, opt.out))
    pinned = subprocess.check_output(["git", "-C", original, "rev-parse", "HEAD"], text=True).strip()
    if pinned != PIN:
        raise SystemExit("wrong original revision")
    subprocess.run(["git", "-C", original, "diff", "--quiet", "HEAD", "--"], check=True)
    if not (original / "dist/bin/codegraph.js").is_file():
        raise SystemExit("reference CLI has not been built")
    before = digest(binary)
    out.mkdir(parents=True, exist_ok=False)
    (out / "manifest.json").write_text(json.dumps({"binary_sha256": before, "reference": PIN}, indent=2) + "\n")
    for script, args, name in (
        ("framework_matrix.py", [original, "--binary", binary, "--all-static"], "synthesis-all-static.json"),
        ("framework_integrations.py", [original, binary], "framework-integrations.json"),
        ("framework_integrations.py", [original, binary, "--native-and-app"], "native-and-app.json"),
    ):
        subprocess.run([sys.executable, "-B", HERE / script, *args, "--output", out / name], check=True)
    if before != digest(binary):
        raise SystemExit("candidate binary changed during measurement")
    return subprocess.run([sys.executable, "-B", HERE / "check_reference.py", out], check=False).returncode


if __name__ == "__main__":
    raise SystemExit(main())
