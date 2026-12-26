#!/usr/bin/env python3
"""Package one real native binary; verify the exact four-target set before distribution."""
from __future__ import annotations

import argparse
import contextlib
import gzip
import hashlib
import json
import os
import pathlib
import re
import shutil
import stat
import tarfile
import tempfile

from client_assets import asset_file, asset_manifest, verify_installed

ROOT = pathlib.Path(__file__).resolve().parents[1]
CARGO_CATALOG = "licenses/cargo/dependencies.json"
MAX_MEMBERS = 8192
MAX_COMPRESSED_BYTES = 512 * 1024 * 1024
MAX_MEMBER_BYTES = 512 * 1024 * 1024
MAX_TOTAL_BYTES = 1024 * 1024 * 1024
MAX_CATALOG_BYTES = 4 * 1024 * 1024
MAX_NOTICE_BYTES = 16 * 1024 * 1024
MAX_TRAILING_PAD = 10_240
BLOCK = 512
READ_CHUNK = 64 * 1024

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
            if any((root / p).is_symlink() for p in relative.parents):
                continue
            canonical_name(relative.as_posix())
            dest = output / f"{pkg}-{version}" / relative
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(f, dest)
            shipped.append(relative.as_posix())
        catalog.append({"package":pkg,"version":version,"spdx":package.get("license"),"noticeFiles":shipped})
    output.mkdir(parents=True, exist_ok=True)
    (output / "dependencies.json").write_text(json.dumps(catalog, indent=2, ensure_ascii=False)+"\n")


def canonical_name(value):
    if (not isinstance(value, str) or len(value) > 255
            or not re.fullmatch(r"[A-Za-z0-9._+/-]+", value)
            or any(part in ("", ".", "..") for part in value.split("/"))):
        raise ValueError(f"unsafe archive entry: {value!r}")
    return value


def source_members(root):
    """Fixed same-source members; Cargo licenses have their own inventory."""
    expected = {p: asset_file(root, p) for p in asset_manifest(root)}
    expected["LICENSE"] = asset_file(root, "LICENSE")
    grammar = root / "crates/kernel/third_party/grammars"
    for path in sorted(grammar.glob("*/*")):
        if path.name in {"LICENSE", "ORIGIN.md"}:
            member = "licenses/" + path.relative_to(grammar).as_posix()
            expected[member] = asset_file(root, path.relative_to(root).as_posix())
    return expected


def member_mode(name):
    return 0o755 if name == "codeweave" else 0o644


def pack(tag, target, binary, root, output, metadata=None):
    archive = output / name(tag, target)
    output.mkdir(parents=True, exist_ok=True)
    with binary.open("rb") as f:
        if not architecture(f.read(32), target):
            raise ValueError("native executable does not match target")
    expected = source_members(root)
    with tempfile.TemporaryDirectory() as work:
        stage = pathlib.Path(work)
        shutil.copy2(binary, stage / "codeweave")
        for member, path in expected.items():
            dest = stage / member
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, dest)
        # Production CLI always supplies actual Cargo metadata. Empty metadata
        # is only useful for controlled synthetic archive tests.
        dependency_notices(metadata if metadata is not None else {"packages": []},
                           stage / "licenses" / "cargo")
        with archive.open("wb") as raw, gzip.GzipFile(fileobj=raw, mode="wb", filename="", mtime=0) as compressed, \
                tarfile.open(fileobj=compressed, mode="w", format=tarfile.USTAR_FORMAT) as tg:
            for path in sorted(stage.rglob("*")):
                if path.is_file():
                    member = canonical_name(path.relative_to(stage).as_posix())
                    header = tarfile.TarInfo(member)
                    header.size, header.mode = path.stat().st_size, member_mode(member)
                    # TarInfo defaults to regular, uid/gid/mtime zero, empty names.
                    with path.open("rb") as f:
                        tg.addfile(header, f)
    with archive_reader(archive) as raw:
        checksum = hashlib.file_digest(raw, "sha256").hexdigest()
        checked_members(raw, target, root)
    archive.with_name(archive.name + ".sha256").write_text(f"{checksum}  {archive.name}\n")
    return archive


def unique_object(pairs):
    value = {}
    for key, item in pairs:
        if key in value:
            raise ValueError("duplicate Cargo notice inventory field")
        value[key] = item
    return value


def cargo_members(tg, members):
    """Exact notice paths from the producer's structured Cargo inventory."""
    catalog = members.get(CARGO_CATALOG)
    if catalog is None or catalog.size > MAX_CATALOG_BYTES:
        raise ValueError("missing or oversized Cargo notice inventory")
    with tg.extractfile(catalog) as f:
        rows = json.load(f, object_pairs_hook=unique_object)
    return cargo_inventory(rows)


def cargo_inventory(rows):
    """The producer's self-declared notice paths, not external license completeness."""
    if not isinstance(rows, list) or len(rows) > MAX_MEMBERS:
        raise ValueError("invalid Cargo notice inventory")
    packages, expected = set(), {CARGO_CATALOG}
    for row in rows:
        if (not isinstance(row, dict) or set(row) != {"package", "version", "spdx", "noticeFiles"}
                or not isinstance(row["package"], str) or not re.fullmatch(r"[a-zA-Z0-9_-]+", row["package"])
                or not isinstance(row["version"], str) or not re.fullmatch(r"[a-zA-Z0-9+.-]+", row["version"])
                or row["spdx"] is not None and not isinstance(row["spdx"], str)
                or not isinstance(row["noticeFiles"], list)):
            raise ValueError("invalid Cargo notice inventory row")
        identity = f'{row["package"]}-{row["version"]}'
        if identity in packages:
            raise ValueError("duplicate Cargo notice package")
        packages.add(identity)
        for path in row["noticeFiles"]:
            relative = canonical_name(path)
            member = canonical_name(f"licenses/cargo/{identity}/{relative}")
            if member in expected:
                raise ValueError("duplicate Cargo notice entry")
            expected.add(member)
            if len(expected) > MAX_MEMBERS:
                raise ValueError("Cargo notice inventory exceeds budget")
    return expected


def archive_stat(st):
    return (st.st_dev, st.st_ino, st.st_mode, st.st_nlink, st.st_size, st.st_mtime_ns, st.st_ctime_ns)


@contextlib.contextmanager
def archive_reader(asset):
    """Use one checked regular-file descriptor for hashing and parsing."""
    observed = asset.lstat()
    if not stat.S_ISREG(observed.st_mode) or not 0 < observed.st_size <= MAX_COMPRESSED_BYTES:
        raise ValueError("not a regular archive within compressed size budget")
    flags = os.O_RDONLY | getattr(os, "O_NOFOLLOW", 0) | getattr(os, "O_NONBLOCK", 0)
    with os.fdopen(os.open(asset, flags), "rb") as raw:
        initial = archive_stat(os.fstat(raw.fileno()))
        if initial != archive_stat(observed):
            raise ValueError("archive identity changed before parsing")
        yield raw
        if (archive_stat(os.fstat(raw.fileno())) != initial
                or archive_stat(asset.lstat()) != initial):
            raise ValueError("archive identity changed during verification")


def physical_octal(field, *, checksum=False):
    """Only the fixed-width ASCII octal spelling produced by our USTAR packer."""
    digits, trailer = (field[:-2], field[-2:]) if checksum else (field[:-1], field[-1:])
    if trailer != (b"\0 " if checksum else b"\0") or not re.fullmatch(rb"[0-7]+", digits):
        raise ValueError("unsafe physical USTAR numeric field")
    return int(digits, 8)


def physical_text(field):
    value, _, rest = field.partition(b"\0")
    if any(rest):
        raise ValueError("unsafe physical USTAR name padding")
    try:
        return value.decode("ascii")
    except UnicodeDecodeError as exc:
        raise ValueError("unsafe non-ASCII physical USTAR name") from exc


def exact_read(stream, length):
    data = stream.read(length)
    if len(data) != length:
        raise ValueError("incomplete physical USTAR archive")
    return data


def physical_inventory(raw, root):
    """Bound the actual USTAR stream before tarfile sees any header.

    Tar parsers interpret and allocate PAX/GNU pseudo-members before exposing
    their logical entries. Only fixed USTAR ordinary-file headers from our
    packer are accepted; skip verified-size bodies in bounded chunks.
    """
    fixed = source_members(root)
    records, seen, prefixes, total = [], set(), {}, 0
    raw.seek(0)
    initial = archive_stat(os.fstat(raw.fileno()))
    with gzip.GzipFile(fileobj=raw, mode="rb") as stream:
        while True:
            header = exact_read(stream, BLOCK)
            if not any(header):
                if any(exact_read(stream, BLOCK)):
                    raise ValueError("missing second zero USTAR terminator")
                pad = stream.read(MAX_TRAILING_PAD + 1)
                if len(pad) > MAX_TRAILING_PAD or len(pad) % BLOCK or any(pad):
                    raise ValueError("unsafe trailing physical USTAR records or padding")
                break
            if header[156:157] != tarfile.REGTYPE or header[257:265] != b"ustar\x0000":
                raise ValueError("unsafe archive entry: nonregular or extended physical USTAR header")
            if physical_octal(header[148:156], checksum=True) != sum(header[:148]) + 8*32 + sum(header[156:]):
                raise ValueError("unsafe physical USTAR header checksum")
            name = physical_text(header[:100])
            prefix = physical_text(header[345:500])
            if not name:
                raise ValueError("unsafe empty physical USTAR name")
            member = canonical_name(prefix + "/" + name if prefix else name)
            if (physical_octal(header[100:108]) != member_mode(member)
                    or physical_octal(header[108:116]) or physical_octal(header[116:124])
                    or physical_octal(header[136:148]) or any(header[157:257])
                    or any(header[265:345]) or any(header[500:512])):
                raise ValueError(f"unsafe archive entry or physical metadata: {member}")
            size = physical_octal(header[124:136])
            if size > MAX_MEMBER_BYTES:
                raise ValueError("archive member exceeds budget")
            total += size
            if len(records) >= MAX_MEMBERS or total > MAX_TOTAL_BYTES:
                raise ValueError("archive member inventory exceeds budget")
            if member in seen:
                raise ValueError("duplicate archive entry")
            seen.add(member)
            parts = member.split("/")
            for i in range(1, len(parts)+1):
                prefix = "/".join(parts[:i])
                if prefixes.setdefault(prefix.casefold(), prefix) != prefix:
                    raise ValueError("casefold archive entry collision")
            if member in fixed:
                if size > 1_048_576 or size != fixed[member].stat().st_size:
                    raise ValueError(f"archive source member differs: {member}")
            elif member == CARGO_CATALOG:
                if size > MAX_CATALOG_BYTES:
                    raise ValueError("oversized Cargo notice inventory")
            elif member.startswith("licenses/cargo/"):
                if size > MAX_NOTICE_BYTES:
                    raise ValueError("Cargo notice member exceeds budget")
            elif member != "codeweave":
                raise ValueError(f"unexpected archive entry: {member}")
            records.append((member, size))
            remaining = size
            while remaining:
                extent = min(remaining, READ_CHUNK)
                exact_read(stream, extent)
                remaining -= extent
            if any(exact_read(stream, (-size) % BLOCK)):
                raise ValueError("unsafe nonzero USTAR member padding")
    if archive_stat(os.fstat(raw.fileno())) != initial:
        raise ValueError("archive identity changed during physical verification")
    raw.seek(0)
    return records


def archive_contents(tg, target, root, physical):
    """Validate the complete logical archive before copying or executing anything."""
    expected = source_members(root)
    members, prefixes, total = {}, {}, 0
    for item in tg:
        member = canonical_name(item.name)
        if member in members:
            raise ValueError("duplicate archive entry")
        if (item.type != tarfile.REGTYPE or item.linkname or item.pax_headers
                or item.mode != member_mode(member) or item.uid != 0 or item.gid != 0
                or item.uname or item.gname or item.mtime != 0):
            raise ValueError(f"unsafe archive entry or metadata: {member}")
        if not 0 <= item.size <= MAX_MEMBER_BYTES:
            raise ValueError("archive member exceeds budget")
        total += item.size
        if len(members) >= MAX_MEMBERS or total > MAX_TOTAL_BYTES:
            raise ValueError("archive member inventory exceeds budget")
        parts = member.split("/")
        for i in range(1,len(parts)+1):
            prefix = "/".join(parts[:i])
            if prefixes.setdefault(prefix.casefold(), prefix) != prefix:
                raise ValueError("casefold archive entry collision")
        members[member] = item
    if [(member, item.size) for member, item in members.items()] != physical:
        raise ValueError("logical archive inventory differs from physical USTAR records")
    for member in members:
        if any(p.as_posix() in members for p in pathlib.PurePosixPath(member).parents if p != pathlib.PurePosixPath(".")):
            raise ValueError("archive file/directory collision")
    main = members.get("codeweave")
    if main is None:
        raise ValueError("no unique executable")
    with tg.extractfile(main) as f:
        if not architecture(f.read(32), target):
            raise ValueError(f"wrong architecture for {target}")
    allowed = set(expected) | {"codeweave"} | cargo_members(tg, members)
    if set(members) != allowed:
        raise ValueError("archive member inventory is incomplete or unexpected")
    for member in sorted(expected, key=lambda member: members[member].offset):
        source, item = expected[member], members[member]
        if item.size != source.stat().st_size:
            raise ValueError(f"archive source member differs: {member}")
        with tg.extractfile(item) as f:
            if f.read() != source.read_bytes():
                raise ValueError(f"archive source member differs: {member}")
    return members


def checked_members(raw, target, root):
    physical = physical_inventory(raw, root)
    with tarfile.open(fileobj=raw, mode="r:gz") as tg:
        return sorted(archive_contents(tg, target, root, physical))


def verify_archive(asset, target, root=ROOT):
    """Validate one exact candidate archive against matching staged source."""
    with archive_reader(asset) as raw:
        return checked_members(raw, target, root)


def unpack(tag, target, directory, destination, root=ROOT):
    """Verify same producer's checksum and stage only vetted ordinary files."""
    asset = directory / name(tag, target)
    sidecar = asset.with_name(asset.name + ".sha256")
    if sidecar.is_symlink() or not sidecar.is_file():
        raise ValueError("missing or unsafe candidate checksum")
    if destination.exists() or destination.is_symlink():
        raise ValueError("destination must not already exist")
    with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
        stage = pathlib.Path(tmp) / "archive"
        stage.mkdir()
        with archive_reader(asset) as raw:
            expected = f"{hashlib.file_digest(raw, 'sha256').hexdigest()}  {asset.name}\n"
            if sidecar.stat().st_size != len(expected) or sidecar.read_text() != expected:
                raise ValueError("SHA256 mismatch or file-name substitution")
            physical = physical_inventory(raw, root)
            with tarfile.open(fileobj=raw, mode="r:gz") as tg:
                members = archive_contents(tg, target, root, physical)
                for member, item in members.items():
                    path = stage / member
                    path.parent.mkdir(parents=True, exist_ok=True)
                    with tg.extractfile(item) as src, path.open("xb") as out:
                        shutil.copyfileobj(src, out)
                    if path.stat().st_size != item.size:
                        raise ValueError(f"incomplete archive member: {member}")
                    path.chmod(member_mode(member))
        # The checked descriptor's final identity verification has completed.
        if destination.exists() or destination.is_symlink():
            raise ValueError("destination already exists")
        stage.rename(destination)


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
        with archive_reader(asset) as raw:
            line = f"{hashlib.file_digest(raw, 'sha256').hexdigest()}  {filename}\n"
            sidecar = directory / (filename + ".sha256")
            if use_sidecars and (sidecar.is_symlink() or not sidecar.is_file() or sidecar.stat().st_size != len(line) or sidecar.read_text() != line):
                raise ValueError(f"SHA256 mismatch or file-name substitution: {filename}")
            checked_members(raw, target, ROOT)
        lines.append(line)
    manifest="".join(lines)
    if "SHA256SUMS" in existing:
        path=directory / "SHA256SUMS"
        if path.is_symlink() or not path.is_file() or path.stat().st_size!=len(manifest) or path.read_text()!=manifest:
            raise ValueError("published SHA256SUMS does not match the complete verified target set")
    return manifest


def verify_stable_install(root, installed):
    """Match every stable installed asset/notice path and fixed-source byte."""
    if installed.is_symlink() or not installed.is_dir():
        raise ValueError("missing or unsafe installed asset root")
    assets = set(asset_manifest(root))
    notices = {name: (source, 1_048_576) for name, source in source_members(root).items()
               if name not in assets}
    catalog = asset_file(installed, CARGO_CATALOG, max_bytes=MAX_CATALOG_BYTES)
    with catalog.open("rb") as f:
        rows = json.load(f, object_pairs_hook=unique_object)
    for member in cargo_inventory(rows):
        if member in notices:
            raise ValueError("duplicate fixed and declared notice member")
        notices[member] = (None, MAX_CATALOG_BYTES if member == CARGO_CATALOG else MAX_NOTICE_BYTES)
    if len(assets) + len(notices) + 1 > MAX_MEMBERS:
        raise ValueError("installed notice inventory exceeds budget")
    verify_installed(root, installed, notice_members=notices)


def stable_formula(tag, directory):
    """Generate a reviewable formula only after actual assets have been reverified."""
    lines=verify(tag, directory).splitlines()
    checksums={line.split("  ")[1]:line.split("  ")[0] for line in lines}
    prefix=f"https://github.com/zanedonovan/codeweave/releases/download/{tag}"
    meta=[
        "class Codeweave < Formula",
        '  desc "Local and self-hosted code graph for coding agents"',
        '  homepage "https://github.com/zanedonovan/codeweave"',
        f'  version "{tag[1:]}"','  license "MIT"', "",
    ]
    for platform, os_name in [("macos","darwin"),("linux","linux")]:
        meta.append(f"  on_{platform} do")
        for t,(family,_) in TARGETS.items():
            if family != os_name:
                continue
            filename = name(tag,t)
            cond, arch = ("arm", "arm64") if t.startswith("aarch64") else ("intel", "x86_64")
            # Homebrew's ArchRequirement consumes one architecture, not an OR-list.
            meta.extend([f"    on_{cond} do", f"      depends_on arch: :{arch}",
                         f'      url "{prefix}/{filename}"',
                         f'      sha256 "{checksums[filename]}"',"    end"])
        meta.extend(["  end",""])
    # Pin the exact verified release manifest for stable; a later HEAD build
    # still validates its own staged source manifest.
    meta.append("  STABLE_CLIENT_ASSETS = " + json.dumps(asset_manifest(ROOT), ensure_ascii=True) + ".freeze")
    meta.append("")
    # Head-only build dependencies do not burden consumers of the pinned binary.
    template = pathlib.Path(__file__).with_name("stable_formula_tail.rb")
    meta.append(template.read_text().rstrip("\n"))
    meta.append("")
    return "\n".join(meta)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    subs = parser.add_subparsers(dest="cmd", required=True)
    one = subs.add_parser("pack")
    one.add_argument("tag"); one.add_argument("target", choices=TARGETS)
    one.add_argument("binary", type=pathlib.Path); one.add_argument("output", type=pathlib.Path)
    one.add_argument("--metadata", required=True, type=pathlib.Path, help="cargo metadata --locked --format-version 1 output")
    extract = subs.add_parser("unpack")
    extract.add_argument("tag"); extract.add_argument("target", choices=TARGETS)
    extract.add_argument("directory", type=pathlib.Path); extract.add_argument("destination", type=pathlib.Path)
    installed = subs.add_parser("verify-installed")
    installed.add_argument("root", type=pathlib.Path); installed.add_argument("installed", type=pathlib.Path)
    installed.add_argument("--with-notices", required=True, action="store_true", help="verify the stable installed notice inventory as well as assets")
    formula = subs.add_parser("formula")
    formula.add_argument("tag"); formula.add_argument("directory",type=pathlib.Path)
    check = subs.add_parser("verify")
    check.add_argument("tag"); check.add_argument("directory", type=pathlib.Path)
    a = parser.parse_args()
    if a.cmd == "pack":
        print(pack(a.tag, a.target, a.binary, pathlib.Path(__file__).resolve().parents[1], a.output, json.loads(a.metadata.read_text())))
    elif a.cmd == "unpack":
        unpack(a.tag, a.target, a.directory, a.destination)
    elif a.cmd == "verify-installed":
        verify_stable_install(a.root, a.installed)
        print("PASS: matching installed client assets and exact notice inventory")
    elif a.cmd == "formula":
        print(stable_formula(a.tag, a.directory), end="")
    else:
        print(verify(a.tag, a.directory), end="")


if __name__ == "__main__":
    main()
