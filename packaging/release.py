#!/usr/bin/env python3
"""Package one real native binary; verify the exact four-target set before distribution."""
from __future__ import annotations

import argparse
import hashlib
import json
import pathlib
import re
import shutil
import tarfile
import tempfile

TARGETS = {
    "aarch64-apple-darwin": ("darwin", 0x0100000C),
    "x86_64-apple-darwin": ("darwin", 0x01000007),
    "aarch64-unknown-linux-gnu": ("linux", 183),
    "x86_64-unknown-linux-gnu": ("linux", 62),
}


def version_tag(tag: str) -> str:
    if not re.fullmatch(r"v(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)", tag):
        raise ValueError("expected an exact stable vMAJOR.MINOR.PATCH tag")
    return tag


def name(tag, target):
    if target not in TARGETS:
        raise ValueError("unsupported target")
    return f"codeweave-{version_tag(tag)}-{target}.tar.gz"


def architecture(header, target):
    os_name, machine = TARGETS[target]
    if os_name == "linux":
        return len(header) >= 20 and header[:6] == b"\x7fELF\x02\x01" and int.from_bytes(header[18:20], "little") == machine
    return len(header) >= 8 and header[:4] == b"\xcf\xfa\xed\xfe" and int.from_bytes(header[4:8], "little") == machine


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def dependency_notices(metadata, output):
    """Ship registry notices and an SPDX declaration inventory, not machine paths."""
    catalog = []
    for package in sorted(metadata["packages"], key=lambda p: (p["name"], p["version"])):
        pkg, version = package["name"], package["version"]
        if not re.fullmatch(r"[a-zA-Z0-9_-]+", pkg) or not re.fullmatch(r"[a-zA-Z0-9+.-]+", version):
            raise ValueError("unexpected Cargo package identity")
        root = pathlib.Path(package["manifest_path"]).resolve().parent
        files = set()
        declared = package.get("license_file")
        if declared:
            files.add(root / declared)
        for file in root.iterdir():
            if file.is_file() and file.name.upper().startswith(("LICENSE", "COPYING", "NOTICE", "COPYRIGHT")):
                files.add(file)
            if file.is_dir() and not file.is_symlink() and file.name.lower() in {"licenses", "licences"}:
                files.update(file.rglob("*"))
        shipped = []
        for f in sorted(files):
            if f.is_symlink() or not f.is_file() or not f.resolve().is_relative_to(root):
                continue
            relative = f.relative_to(root)
            dest = output / f"{pkg}-{version}" / relative
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(f, dest)
            shipped.append(relative.as_posix())
        catalog.append({"package":pkg,"version":version,"spdx":package.get("license"),"noticeFiles":shipped})
    output.mkdir(parents=True, exist_ok=True)
    (output / "dependencies.json").write_text(json.dumps(catalog, indent=2, ensure_ascii=False)+"\n")


def pack(tag, target, binary, root, output, metadata=None):
    archive = output / name(tag, target)
    output.mkdir(parents=True, exist_ok=True)
    with binary.open("rb") as f:
        if not architecture(f.read(32), target):
            raise ValueError("native executable does not match target")
    with tempfile.TemporaryDirectory() as work:
        stage = pathlib.Path(work)
        shutil.copy2(binary, stage / "codeweave")
        (stage / "codeweave").chmod(0o755)
        shutil.copyfile(root / "LICENSE", stage / "LICENSE")
        grammar_root = root / "crates/kernel/third_party/grammars"
        for path in sorted(grammar_root.glob("*/*")):
            if path.name in {"LICENSE", "ORIGIN.md"}:
                dest = stage / "licenses" / path.relative_to(grammar_root)
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(path, dest)
        if metadata is not None:
            dependency_notices(metadata, stage / "licenses" / "cargo")
        with tarfile.open(archive, "w:gz") as tg:
            for path in sorted(stage.rglob("*")):
                if path.is_file():
                    tg.add(path, arcname=str(path.relative_to(stage)), recursive=False)
    archive.with_name(archive.name + ".sha256").write_text(f"{digest(archive)}  {archive.name}\n")
    return archive


def verify(tag, directory):
    expected = {name(tag, target): target for target in TARGETS}
    assets = set(expected)
    sidecars = {f"{n}.sha256" for n in expected}
    # CI contributes four sidecars; the public release contributes one SUMS file.
    # An external download can be reverified directly without reconstructing either.
    existing = {p.name for p in directory.iterdir()}
    if existing not in (assets|sidecars, assets|{"SHA256SUMS"}, assets|sidecars|{"SHA256SUMS"}):
        raise ValueError("expected exactly four archives and a complete checksum set")
    use_sidecars=sidecars.issubset(existing)
    lines = []
    for filename, target in sorted(expected.items()):
        asset = directory / filename
        if asset.is_symlink() or not asset.is_file():
            raise ValueError("not a regular archive")
        line = f"{digest(asset)}  {filename}\n"
        sidecar = directory / (filename + ".sha256")
        if use_sidecars and (sidecar.is_symlink() or not sidecar.is_file() or sidecar.stat().st_size != len(line) or sidecar.read_text() != line):
            raise ValueError(f"SHA256 mismatch or file-name substitution: {filename}")
        with tarfile.open(asset, "r:gz") as tg:
            members = tg.getmembers()
            main = [m for m in members if m.name == "codeweave"]
            if len(main) != 1 or not main[0].isfile() or not main[0].mode & 0o111:
                raise ValueError("no unique executable")
            for item in members:
                p = pathlib.PurePosixPath(item.name)
                if not item.isfile() or p.is_absolute() or ".." in p.parts:
                    raise ValueError("unsafe archive entry")
            with tg.extractfile(main[0]) as f:
                if not architecture(f.read(32), target):
                    raise ValueError(f"wrong architecture for {target}")
        lines.append(line)
    manifest="".join(lines)
    if "SHA256SUMS" in existing:
        path=directory / "SHA256SUMS"
        if path.is_symlink() or not path.is_file() or path.stat().st_size!=len(manifest) or path.read_text()!=manifest:
            raise ValueError("published SHA256SUMS does not match the complete verified target set")
    return manifest


def stable_formula(tag, directory):
    """Generate a reviewable formula only after actual assets have been reverified."""
    lines=verify(tag, directory).splitlines()
    checksums={line.split("  ")[1]:line.split("  ")[0] for line in lines}
    prefix=f"https://github.com/zanedonovan/codeweave/releases/download/{tag}"
    meta=[
        "class Codeweave < Formula",
        '  desc "Local and self-hosted code graph for coding agents"',
        '  homepage "https://github.com/zanedonovan/codeweave"',
        f'  version "{tag[1:]}"','  license "MIT"', '  depends_on arch: [:arm64, :x86_64]', "",
    ]
    for platform, os_name in [("macos","darwin"),("linux","linux")]:
        meta.append(f"  on_{platform} do")
        for t,(family,_) in TARGETS.items():
            if family != os_name:
                continue
            filename = name(tag,t)
            cond = "arm" if t.startswith("aarch64") else "intel"
            meta.extend([f"    on_{cond} do",f'      url "{prefix}/{filename}"',
                         f'      sha256 "{checksums[filename]}"',"    end"])
        meta.extend(["  end",""])
    meta.extend(["  def install",'    bin.install "codeweave"',
                 '    bin.install_symlink "codeweave" => "spannercg"',
                 '    pkgshare.install "licenses", "LICENSE"',"  end","","  test do",
                 '    assert_match version.to_s, shell_output("#{bin}/codeweave --version")',"  end","end",""])
    return "\n".join(meta)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    subs = parser.add_subparsers(dest="cmd", required=True)
    one = subs.add_parser("pack")
    one.add_argument("tag"); one.add_argument("target", choices=TARGETS)
    one.add_argument("binary", type=pathlib.Path); one.add_argument("output", type=pathlib.Path)
    one.add_argument("--metadata", required=True, type=pathlib.Path, help="cargo metadata --locked --format-version 1 output")
    formula = subs.add_parser("formula")
    formula.add_argument("tag"); formula.add_argument("directory",type=pathlib.Path)
    check = subs.add_parser("verify")
    check.add_argument("tag"); check.add_argument("directory", type=pathlib.Path)
    a = parser.parse_args()
    if a.cmd == "pack":
        print(pack(a.tag, a.target, a.binary, pathlib.Path(__file__).resolve().parents[1], a.output, json.loads(a.metadata.read_text())))
    elif a.cmd == "formula":
        print(stable_formula(a.tag, a.directory), end="")
    else:
        print(verify(a.tag, a.directory), end="")


if __name__ == "__main__":
    main()
