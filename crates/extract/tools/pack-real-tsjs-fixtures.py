#!/usr/bin/env python3
"""Pack exact licensed source bytes from an existing, pinned upstream checkout."""
import argparse
import gzip
import hashlib
import json
from pathlib import Path
import subprocess

MANIFEST_SHA = "4dc0a3504bf250e5adeb7dc271b785dfed4f17767d4e817a3a126779a397b52f"


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream", type=Path)
    parser.add_argument("output", type=Path, help="New fixture directory")
    options = parser.parse_args()
    root = Path(__file__).resolve().parents[1] / "tests/real-tsjs-oracle"
    manifest_bytes = (root / "manifest.json").read_bytes()
    if sha256(manifest_bytes) != MANIFEST_SHA:
        raise ValueError("unexpected oracle manifest")
    manifest = json.loads(manifest_bytes)
    upstream = options.upstream.resolve(strict=True)
    commit = subprocess.check_output(
        ["git", "-C", upstream, "rev-parse", "HEAD"], text=True
    ).strip()
    if commit != manifest["upstream"]:
        raise ValueError(f"incorrect upstream commit: {commit}")
    checkout_files = {}
    for path in ["LICENSE", "__tests__/kernel-tsjs-parity.test.ts"]:
        raw = (upstream / path).read_bytes()
        if sha256(raw) != manifest["source_pins"][path]:
            raise ValueError(f"incorrect provenance: {path}")
        checkout_files[path] = raw
    for case in manifest["cases"]:
        path = case["path"]
        raw = (upstream / path).read_bytes()
        if len(raw) != case["bytes"] or sha256(raw) != case["source_sha256"]:
            raise ValueError(f"incorrect source bytes: {path}")
        checkout_files[path] = raw

    # Do not overwrite any input or existing evidence directory.
    output = options.output
    output.mkdir(parents=True, exist_ok=False)
    (output / "manifest.json").write_bytes(manifest_bytes)
    (output / "LICENSE").write_bytes(checkout_files["LICENSE"])
    test = "__tests__/kernel-tsjs-parity.test.ts"
    origin = output / "origin" / test
    origin.parent.mkdir(parents=True)
    origin.write_bytes(checkout_files[test])
    for case in manifest["cases"]:
        path = case["path"]
        fixture = output / "sources" / (path + ".gz")
        fixture.parent.mkdir(parents=True, exist_ok=True)
        with fixture.open("xb") as file:
            with gzip.GzipFile(filename="", mode="wb", fileobj=file,
                               compresslevel=9, mtime=0) as writer:
                writer.write(checkout_files[path])
        if gzip.decompress(fixture.read_bytes()) != checkout_files[path]:
            raise ValueError(f"compressed source mismatch: {path}")
        print(f"{case['source_sha256']}  {path}")


if __name__ == "__main__":
    main()
