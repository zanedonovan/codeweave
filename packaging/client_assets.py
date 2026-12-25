#!/usr/bin/env python3
"""Verify the exact inert client/service asset installation against matching source."""
from __future__ import annotations

import argparse
import os
import pathlib
import re
import stat

MANIFEST = "packaging/client-assets.txt"
FIXED = {".agents/plugins/marketplace.json", "docs/clients.md",
         "docs/service/codeweave.service.example",
         "docs/service/local.codeweave.plist.example", MANIFEST}


def asset_file(root: pathlib.Path, relative: str, *, max_bytes: int = 1_048_576) -> pathlib.Path:
    """Validate every relative component in the trusted staged source."""
    parts = relative.split("/")
    if not re.fullmatch(r"[A-Za-z0-9._/-]+", relative) or any(p in ("", ".", "..") for p in parts):
        raise ValueError(f"invalid client asset path: {relative!r}")
    current = root
    for i, part in enumerate(parts):
        current = current / part
        mode = current.lstat().st_mode
        if not (stat.S_ISREG(mode) if i == len(parts)-1 else stat.S_ISDIR(mode)):
            raise ValueError(f"unsafe client asset: {relative}")
    leaf = current.stat()
    if leaf.st_nlink != 1:
        raise ValueError(f"unsafe multiply-linked client asset: {relative}")
    if leaf.st_size > max_bytes:
        raise ValueError(f"client asset exceeds budget: {relative}")
    return current


def asset_manifest(root: pathlib.Path) -> list[str]:
    path = asset_file(root, MANIFEST)
    if path.stat().st_size > 16_384:
        raise ValueError("client asset manifest exceeds budget")
    text = path.read_bytes().decode("ascii")
    if not text.endswith("\n") or "\r" in text:
        raise ValueError("invalid client asset manifest")
    names = text[:-1].split("\n")
    if (not 1 <= len(names) <= 128 or names != sorted(set(names))
            or not FIXED.issubset(names)
            or any(n not in FIXED and not n.startswith("plugin/") for n in names)):
        raise ValueError("invalid client asset manifest")
    seen = {}
    for name in names:
        if not re.fullmatch(r"[A-Za-z0-9._/-]+", name) or any(p in ("", ".", "..") for p in name.split("/")):
            raise ValueError("invalid client asset manifest path")
        parts = name.split("/")
        for i in range(1, len(parts)+1):
            prefix = "/".join(parts[:i])
            if seen.setdefault(prefix.casefold(), prefix) != prefix:
                raise ValueError("invalid client asset manifest: casefold collision")
    for name in names:
        asset_file(root, name)
    return names


def verify_installed(root: pathlib.Path, installed: pathlib.Path, *, notice_members=None) -> None:
    # The ordinary HEAD path has no extras. Stable callers supply only the
    # independently validated fixed/declared notice inventory, never globs.
    expected = {name: (asset_file(root, name), 1_048_576) for name in asset_manifest(root)}
    if notice_members is not None:
        if set(expected) & set(notice_members):
            raise ValueError("duplicate installed source and notice member")
        expected.update(notice_members)
    spellings = {}
    for name in expected:
        parts = name.split("/")
        for i in range(1,len(parts)+1):
            prefix = "/".join(parts[:i])
            if spellings.setdefault(prefix.casefold(), prefix) != prefix:
                raise ValueError("casefold installed asset path collision")
            if i < len(parts) and prefix in expected:
                raise ValueError("installed asset file/directory collision")
    if installed.is_symlink() or not installed.is_dir():
        raise ValueError("missing or unsafe installed asset root")
    names = set()
    directories = {p.as_posix() for name in expected for p in pathlib.PurePosixPath(name).parents if p != pathlib.PurePosixPath(".")}
    for directory, dirs, files in os.walk(installed, followlinks=False):
        parent = pathlib.Path(directory)
        for name in dirs:
            child = parent / name
            if not stat.S_ISDIR(child.lstat().st_mode) or child.relative_to(installed).as_posix() not in directories:
                raise ValueError(f"unexpected or unsafe installed asset directory: {child.name}")
        for name in files:
            child = parent / name
            relative = child.relative_to(installed).as_posix()
            observed = child.lstat()
            if relative not in expected or not stat.S_ISREG(observed.st_mode) or observed.st_nlink != 1:
                raise ValueError(f"unexpected or unsafe installed asset: {relative}")
            source, limit = expected[relative]
            if observed.st_size > limit:
                raise ValueError(f"installed asset exceeds budget: {relative}")
            if source is not None and (observed.st_size != source.stat().st_size or child.read_bytes() != source.read_bytes()):
                raise ValueError(f"installed client asset differs from source: {relative}")
            names.add(relative)
    if names != set(expected):
        raise ValueError("incomplete installed client asset set")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=pathlib.Path)
    p.add_argument("installed", type=pathlib.Path)
    a = p.parse_args()
    verify_installed(a.root, a.installed)
    print("PASS: exact matching inert client and service assets")
