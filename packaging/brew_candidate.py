#!/usr/bin/env python3
"""Private, same-attempt packaged Brew QA only. Never publish or promote a formula."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import stat
import subprocess
import tarfile
import tomllib

import release as R
from linux_qa_attempt import held_regular, regular, small_bytes

SCOPE = "packaged-brew-candidate-qa-only"
REPO = "zanedonovan/codeweave"
STAMP_NAME = "candidate.json"
MAX_META = 128 * 1024
HOSTS = {
    "aarch64-apple-darwin": ("Darwin", "arm64"),
    "x86_64-apple-darwin": ("Darwin", "x86_64"),
    "aarch64-unknown-linux-gnu": ("Linux", "aarch64"),
    "x86_64-unknown-linux-gnu": ("Linux", "x86_64"),
}


def need(ok, message):
    if not ok:
        raise ValueError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def encode(value):
    return (json.dumps(value, sort_keys=True, indent=2) + "\n").encode()


def unique(pairs):
    out = {}
    for key, value in pairs:
        need(key not in out, "duplicate packaged QA stamp field")
        out[key] = value
    return out


def read_json(path):
    return json.loads(small_bytes(path, MAX_META), object_pairs_hook=unique)


def require_dir(path):
    need(path.is_dir() and path.absolute() == path.resolve(strict=True),
         "expected canonical QA directory")
    return path


def identity(commit, tree, run, attempt, ref, repository=REPO):
    need(repository == REPO and all(isinstance(s, str) and re.fullmatch(r"[0-9a-f]{40}", s)
                                    for s in (commit, tree))
         and all(isinstance(s, str) and re.fullmatch(r"[1-9][0-9]*", s) for s in (run, attempt))
         and isinstance(ref, str) and re.fullmatch(r"refs/heads/qa/binaries-brew-[A-Za-z0-9._-]+", ref),
         "invalid packaged Brew QA identity")
    return dict(scope=SCOPE, repository=repository, commit=commit, tree=tree,
                run_id=run, run_attempt=attempt, ref=ref)


def current_identity(root=R.ROOT):
    env = os.environ
    need(env.get("GITHUB_EVENT_NAME") == "push", "packaged Brew QA requires explicit push route")
    def git(*args):
        return subprocess.check_output(["git", "-C", root, *args], text=True).strip()
    commit = env.get("GITHUB_SHA")
    need(git("rev-parse", "HEAD") == commit, "candidate source mismatch")
    subprocess.run(["git", "-C", root, "diff", "--quiet", "HEAD", "--"], check=True)
    return identity(commit, git("rev-parse", "HEAD^{tree}"), env.get("GITHUB_RUN_ID"),
                    env.get("GITHUB_RUN_ATTEMPT"), env.get("GITHUB_REF"),
                    env.get("GITHUB_REPOSITORY"))


def fixed_identity(value):
    need(isinstance(value, dict) and value == identity(value["commit"], value["tree"],
         value["run_id"], value["run_attempt"], value["ref"], value["repository"]),
         "wrong packaged Brew QA identity")


def require_host(target):
    need(target in HOSTS and (platform.system(), platform.machine()) == HOSTS[target],
         "packaged QA host does not match native target")


def file_fact(path, limit=R.MAX_MEMBER_BYTES):
    with held_regular(path, limit, allow_empty=True) as raw:
        return {"sha256": hashlib.file_digest(raw, "sha256").hexdigest(),
                "bytes": os.fstat(raw.fileno()).st_size}


def exact_artifacts(tag, directory):
    require_dir(directory)
    expected = {R.name(tag, target) for target in R.TARGETS}
    names = expected | {name + ".sha256" for name in expected} | {"SHA256SUMS"}
    need({p.name for p in directory.iterdir()} == names, "expected complete verified four-archive attempt")
    for filename in names:
        regular(directory / filename)
    return names


def archive_facts(asset, target, root=R.ROOT):
    """The actual held archive; inspect its full vetted member inventory."""
    sidecar = asset.with_name(asset.name + ".sha256")
    before = small_bytes(sidecar, 4096)
    with held_regular(asset, R.MAX_COMPRESSED_BYTES) as raw:
        digest = hashlib.file_digest(raw, "sha256").hexdigest()
        need(before == f"{digest}  {asset.name}\n".encode(), "candidate sidecar SHA256 mismatch")
        inventory = R.physical_inventory(raw, root)
        with tarfile.open(fileobj=raw, mode="r:gz") as tg:
            entries = R.archive_contents(tg, target, root, inventory)
            members = {}
            # Read in physical order, not one decompression per member.
            for member, item in sorted(entries.items(), key=lambda row: row[1].offset_data):
                with tg.extractfile(item) as source:
                    members[member] = {"sha256": hashlib.file_digest(source, "sha256").hexdigest(),
                                       "bytes": item.size}
        need(small_bytes(sidecar, 4096) == before, "candidate sidecar changed")
    return dict(archive=asset.name, archive_sha256=digest, sidecar_sha256=sha(before),
                executable=members["codeweave"], inventory_sha256=sha(encode(members))), members


def build_stamp(tag, directory, expected, root=R.ROOT):
    fixed_identity(expected)
    exact_artifacts(tag, directory)
    sums = small_bytes(directory / "SHA256SUMS", 16_384)
    # The canonical generator requires all four real target archives and
    # their exact source assets. This is not a Linux reference-only receipt.
    canonical = R.stable_formula(tag, directory).encode()
    records = {}
    for target in R.TARGETS:
        record, _ = archive_facts(directory / R.name(tag, target), target, root)
        records[target] = record
    wanted = "".join(f'{r["archive_sha256"]}  {r["archive"]}\n'
                     for r in sorted(records.values(), key=lambda r:r["archive"])).encode()
    need(sums == wanted == small_bytes(directory / "SHA256SUMS", 16_384),
         "complete checksum set differs from actual target archives")
    stamp = dict(expected, tag=tag, checksum_sha256=sha(sums),
                 canonical_formula_sha256=sha(canonical), archives=records)
    return stamp, canonical


def rewrite_formula(canonical, tag, directory, stamp):
    """Replace only the four exact stable URLs, never the source HEAD URL."""
    exact_artifacts(tag, directory)
    need(sha(canonical) == stamp["canonical_formula_sha256"], "wrong canonical formula digest")
    local = canonical
    replacements = []
    for target in R.TARGETS:
        asset = directory / R.name(tag, target)
        record = stamp["archives"][target]
        need(record["archive"] == asset.name, "wrong target archive identity")
        # A local path still names the same stamped bytes.
        need(file_fact(asset, R.MAX_COMPRESSED_BYTES)["sha256"] == record["archive_sha256"],
             "archive changed before local formula rewrite")
        old = f'      url "https://github.com/{REPO}/releases/download/{tag}/{asset.name}"\n'.encode()
        new = f'      url "{asset.as_uri()}"\n'.encode()
        hash_line = f'      sha256 "{record["archive_sha256"]}"\n'.encode()
        need(local.count(old + hash_line) == 1 and local.count(old) == 1,
             "missing, repeated or altered exact stable URL/checksum")
        need(local.count(new) == 0, "unexpected preexisting local archive URL")
        local = local.replace(old, new, 1)
        replacements.append((old, new))
    reverse = local
    for old, new in replacements:
        need(reverse.count(new) == 1, "wrong local archive URL inventory")
        reverse = reverse.replace(new, old, 1)
    need(reverse == canonical, "stable formula changed beyond local URL rewrite")
    return local


def bound(tag, directory, stamp_path, expected):
    stamp = read_json(stamp_path)
    actual, canonical = build_stamp(tag, directory, expected)
    need(stamp == actual, "verified candidate stamp/attempt/archive mismatch")
    return stamp, canonical


def prepare(tag, directory, stamp_path, target, output, expected):
    require_host(target)
    stamp, canonical = bound(tag, directory, stamp_path, expected)
    localized = rewrite_formula(canonical, tag, directory, stamp)
    need(output.parent.absolute() == output.parent.resolve(strict=True),
         "noncanonical private formula destination")
    output.mkdir(mode=0o700, exist_ok=False)
    (output / "canonical.rb").write_bytes(canonical)
    (output / "codeweave.rb").write_bytes(localized)
    prepared = dict(stamp_sha256=sha(small_bytes(stamp_path, MAX_META)),
                    target=target, archive_sha256=stamp["archives"][target]["archive_sha256"],
                    canonical_formula_sha256=sha(canonical), local_formula_sha256=sha(localized))
    (output / "prepared.json").write_bytes(encode(prepared))
    return prepared


def installed_facts(tag, directory, stamp_path, target, prepared_dir, keg, expected):
    require_host(target)
    stamp, canonical = bound(tag, directory, stamp_path, expected)
    require_dir(prepared_dir)
    local = rewrite_formula(canonical, tag, directory, stamp)
    need(small_bytes(prepared_dir/"canonical.rb", MAX_META) == canonical and
         small_bytes(prepared_dir/"codeweave.rb", MAX_META) == local, "prepared formula changed")
    prepared = dict(stamp_sha256=sha(small_bytes(stamp_path, MAX_META)),
                    target=target, archive_sha256=stamp["archives"][target]["archive_sha256"],
                    canonical_formula_sha256=sha(canonical), local_formula_sha256=sha(local))
    need(read_json(prepared_dir/"prepared.json") == prepared, "prepared stamp or target changed")
    require_dir(keg)
    need(keg.name == tag[1:], "wrong installed keg version")
    archive, members = archive_facts(directory / R.name(tag, target), target)
    need(archive == stamp["archives"][target], "archive changed after install")
    binary = keg/"bin/codeweave"
    installed = file_fact(binary)
    with held_regular(binary, R.MAX_MEMBER_BYTES) as raw:
        need(R.architecture(raw.read(32), target), "wrong installed executable architecture")
    need(installed == members.pop("codeweave") and os.access(binary, os.X_OK),
         "installed executable differs from candidate member")
    alias = keg/"bin/spannercg"
    need(alias.is_symlink() and os.readlink(alias) == "codeweave" and alias.resolve(strict=True) == binary,
         "wrong installed compatibility link")
    scope = keg/"share/codeweave"
    require_dir(scope)
    R.verify_stable_install(R.ROOT, scope)
    actual = {}
    for path in scope.rglob("*"):
        mode = path.lstat().st_mode
        if stat.S_ISDIR(mode):
            continue
        relative = R.canonical_name(path.relative_to(scope).as_posix())
        actual[relative] = file_fact(path)
    need(actual == members, "installed asset/notice bytes differ from candidate archive")
    return dict(prepared, installed_executable=installed, installed_members=len(actual),
                installed_inventory_sha256=sha(encode(actual)), installed_alias="codeweave",
                host=list(HOSTS[target]), scope=SCOPE)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="cmd", required=True)
    for name in ("stamp", "prepare", "check-installed"):
        p = sub.add_parser(name)
        p.add_argument("tag")
        p.add_argument("directory", type=Path)
        if name == "stamp":
            p.add_argument("output", type=Path)
        else:
            p.add_argument("stamp", type=Path)
            p.add_argument("target", choices=R.TARGETS)
            p.add_argument("prepared", type=Path)
        if name == "check-installed":
            p.add_argument("keg", type=Path)
    a = parser.parse_args()
    expected = current_identity()
    with (R.ROOT / 'crates/cli/Cargo.toml').open('rb') as source:
        need(a.tag == 'v' + tomllib.load(source)['package']['version'], 'candidate tag differs from source version')
    if a.cmd == "stamp":
        stamp, _ = build_stamp(a.tag, a.directory, expected)
        with a.output.open("xb") as out:
            out.write(encode(stamp))
    elif a.cmd == "prepare":
        print(json.dumps(prepare(a.tag, a.directory, a.stamp, a.target, a.prepared, expected), sort_keys=True))
    else:
        print(json.dumps(installed_facts(a.tag, a.directory, a.stamp, a.target, a.prepared, a.keg, expected), sort_keys=True))


if __name__ == "__main__":
    main()
