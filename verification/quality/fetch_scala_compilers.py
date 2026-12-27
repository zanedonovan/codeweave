"""Verify, copy or populate the pinned job-local Scala compiler dependencies."""
import argparse
import ctypes
import hashlib
import json
import os
import re
import stat
import subprocess
import sys
import tempfile
from contextlib import contextmanager
from pathlib import Path
from urllib.parse import urlsplit

from body_dialect import TOOL, JARS
from whole_body import need

MAX_JAR_BYTES = 32 * 1024 * 1024
MAX_MANIFEST_BYTES = 64 * 1024
JAR_COUNT = 11
MAVEN = "https://repo.maven.apache.org"
RENAME_NOREPLACE = 1


def identity(st):
    return (st.st_dev, st.st_ino, st.st_mode, st.st_nlink, st.st_size,
            st.st_mtime_ns, st.st_ctime_ns)


class HeldDirectory:
    """A canonical directory held throughout one verification or copy operation."""
    def __init__(self, path, *, stable=True):
        self.path = path.absolute()
        self.stable = stable
        self.children = {}

    def snapshot(self, st):
        return identity(st) if self.stable else (st.st_dev, st.st_ino, st.st_mode)

    def check(self):
        need(self.path.resolve(strict=True) == self.path
             and self.snapshot(self.path.lstat()) == self.initial
             and self.snapshot(os.fstat(self.fd)) == self.initial,
             "compiler directory changed: " + str(self.path))

    @contextmanager
    def hold(self):
        initial = self.path.lstat()
        need(stat.S_ISDIR(initial.st_mode) and self.path.resolve(strict=True) == self.path,
             "compiler directory must be real and canonical: " + str(self.path))
        self.initial = self.snapshot(initial)
        # Walk each component without following links, not just the final one.
        flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
        fd = os.open(self.path.anchor, flags)
        try:
            for part in self.path.parts[1:]:
                next_fd = os.open(part, flags, dir_fd=fd)
                os.close(fd)
                fd = next_fd
            self.fd = fd
            self.check()
            yield self
        finally:
            os.close(fd)

    def inventory(self, manifest):
        self.check()
        need(set(os.listdir(self.fd)) == {entry["file"] for entry in manifest},
             "unexpected compiler directory inventory")
        for name, initial in self.children.items():
            need(identity(os.stat(name, dir_fd=self.fd, follow_symlinks=False)) == initial,
                 "compiler input changed after read: " + name)
        self.check()


def checked_bytes(directory, name, expected, limit):
    """Read one bounded held regular child relative to the held directory."""
    directory.check()
    initial = os.stat(name, dir_fd=directory.fd, follow_symlinks=False)
    need(stat.S_ISREG(initial.st_mode) and initial.st_nlink == 1
         and 0 < initial.st_size <= limit, "unsafe compiler input: " + name)
    fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=directory.fd)
    with os.fdopen(fd, "rb") as stream:
        need(identity(os.fstat(stream.fileno())) == identity(initial),
             "compiler input changed before read: " + name)
        raw = stream.read(limit + 1)
        need(len(raw) == initial.st_size
             and identity(os.fstat(stream.fileno())) == identity(initial)
             and identity(os.stat(name, dir_fd=directory.fd, follow_symlinks=False)) == identity(initial),
             "compiler input changed during read: " + name)
    directory.check()
    need(hashlib.sha256(raw).hexdigest() == expected,
         "unexpected compiler digest: " + name)
    directory.children[name] = identity(initial)
    return raw


def entries():
    with HeldDirectory(TOOL).hold() as directory:
        raw = checked_bytes(directory, "compiler-jars.json", JARS, MAX_MANIFEST_BYTES)
    def unique_fields(pairs):
        fields = {}
        for key, value in pairs:
            need(key not in fields, "duplicate compiler manifest field")
            fields[key] = value
        return fields
    manifest = json.loads(raw, object_pairs_hook=unique_fields)
    need(isinstance(manifest, list) and len(manifest) == JAR_COUNT,
         "unexpected compiler artifact count")
    names = set()
    for entry in manifest:
        need(isinstance(entry, dict) and set(entry) == {"file", "sha256", "url"}
             and all(isinstance(v, str) for v in entry.values()), "invalid compiler artifact")
        name, digest, url = entry["file"], entry["sha256"], entry["url"]
        parsed = urlsplit(url)
        need(re.fullmatch(r"[a-z0-9._-]+\.jar", name)
             and name not in names and re.fullmatch(r"[0-9a-f]{64}", digest)
             and parsed.scheme == "https" and parsed.netloc == "repo.maven.apache.org"
             and not parsed.query and not parsed.fragment
             and re.fullmatch(r"/maven2/org/[a-zA-Z0-9._/-]+", parsed.path)
             and not any(part in ("", ".", "..") for part in parsed.path[1:].split("/"))
             and parsed.path.endswith("/" + name) and url == MAVEN + parsed.path,
             "unexpected compiler artifact: " + name)
        names.add(name)
    return manifest


def verify_held(directory, manifest):
    directory.inventory(manifest)
    for entry in manifest:
        checked_bytes(directory, entry["file"], entry["sha256"], MAX_JAR_BYTES)
    directory.inventory(manifest)


def verify(path, manifest=None):
    manifest = entries() if manifest is None else manifest
    with HeldDirectory(path).hold() as directory:
        verify_held(directory, manifest)


def absent(directory, name):
    directory.check()
    try:
        os.stat(name, dir_fd=directory.fd, follow_symlinks=False)
    except FileNotFoundError:
        return
    raise ValueError("compiler output already exists: " + name)


def rename_no_replace(source, name, destination, target):
    """Linux workflow only: atomic publication cannot replace an existing name."""
    need(sys.platform == "linux", "compiler dependency publication requires Linux")
    libc = ctypes.CDLL(None, use_errno=True)
    rename = getattr(libc, "renameat2", None)
    need(rename is not None, "compiler dependency publication requires renameat2")
    rename.argtypes = [ctypes.c_int, ctypes.c_char_p, ctypes.c_int,
                       ctypes.c_char_p, ctypes.c_uint]
    rename.restype = ctypes.c_int
    if rename(source.fd, os.fsencode(name), destination.fd, os.fsencode(target), RENAME_NOREPLACE):
        err = ctypes.get_errno()
        raise OSError(err, os.strerror(err), target)


def populate(out, manifest, writer, before_publish=lambda: None):
    """Publish only a complete verified directory; clean failed private staging."""
    out = out.absolute()
    # The job-local parent will change when we create/remove our staging directory.
    with HeldDirectory(out.parent, stable=False).hold() as parent:
        absent(parent, out.name)
        with tempfile.TemporaryDirectory(prefix=".scala-compilers-", dir=parent.path) as work:
            stage = Path(work) / "jars"
            stage.mkdir(mode=0o700)
            writer(stage)
            with HeldDirectory(stage).hold() as prepared, HeldDirectory(stage.parent).hold() as private:
                verify_held(prepared, manifest)
                before_publish()
                parent.check()
                private.check()
                prepared.inventory(manifest)
                need(identity(os.stat(stage.name, dir_fd=private.fd, follow_symlinks=False))
                     == prepared.initial, "compiler staging changed before publication")
                # No check-then-rename race: an intervening empty directory is refused.
                rename_no_replace(private, stage.name, parent, out.name)
                parent.check()
                need(identity(os.stat(out.name, dir_fd=parent.fd, follow_symlinks=False))
                     == identity(os.fstat(prepared.fd)), "compiler output changed during publication")


def download(entry, dest):
    # curl retries transient failures (including 429) with exponential backoff
    # and Retry-After support. Bound the total subprocess as well as a transfer.
    # No redirect following, config file, arbitrary host or executable install.
    result = subprocess.run(
        ["curl", "--disable", "--silent", "--show-error", "--fail",
         "--proto", "=https", "--connect-timeout", "15", "--max-time", "90",
         "--retry", "4", "--retry-max-time", "240", "--max-filesize", str(MAX_JAR_BYTES),
         "--write-out", "%{http_code}", "--output", str(dest), entry["url"]],
        check=True, stdout=subprocess.PIPE, timeout=360,
    )
    need(result.stdout == b"200", "unexpected compiler HTTP status")
    with HeldDirectory(dest.parent).hold() as directory:
        checked_bytes(directory, dest.name, entry["sha256"], MAX_JAR_BYTES)


def fetch(out):
    manifest = entries()
    def writer(stage):
        for entry in manifest:
            download(entry, stage / entry["file"])
    populate(out, manifest, writer)


def copy_from(cache, out):
    """A cache hit is only input bytes, never a compiler/test receipt."""
    manifest = entries()
    with HeldDirectory(cache).hold() as source:
        source.inventory(manifest)
        def writer(stage):
            for entry in manifest:
                raw = checked_bytes(source, entry["file"], entry["sha256"], MAX_JAR_BYTES)
                with (stage / entry["file"]).open("xb") as stream:
                    stream.write(raw)
            source.inventory(manifest)
        populate(out, manifest, writer, lambda: source.inventory(manifest))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--verify", action="store_true")
    mode.add_argument("--copy-from", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    if args.verify:
        verify(args.output)
    elif args.copy_from is not None:
        copy_from(args.copy_from, args.output)
    else:
        fetch(args.output)
