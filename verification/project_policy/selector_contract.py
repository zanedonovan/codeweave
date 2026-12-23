"""CLI regression control for selector errors, using only two temporary roots and one SQLite DB."""
import argparse
import contextlib
import ctypes
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile


@contextlib.contextmanager
def observe_file_access(path):
    """Report Linux kernel-access events on the foreign file, not just unchanged bytes."""
    if sys.platform != "linux":
        yield None
        return
    libc = ctypes.CDLL(None, use_errno=True)
    fd = libc.inotify_init1(os.O_NONBLOCK | os.O_CLOEXEC)
    if fd < 0:
        raise OSError(ctypes.get_errno(), "inotify_init1")
    try:
        # IN_ACCESS, IN_MODIFY, IN_ATTRIB, IN_CLOSE_WRITE, IN_OPEN on this inode.
        if libc.inotify_add_watch(fd, os.fsencode(path), 0x2F) < 0:
            raise OSError(ctypes.get_errno(), "inotify_add_watch")
        def observed():
            try:
                return bool(os.read(fd, 65536))
            except BlockingIOError:
                return False
        yield observed
    finally:
        os.close(fd)


def state(cx):
    revision = cx.execute("SELECT revision FROM repo WHERE id='r'").fetchone()[0]
    names = set(cx.execute("SELECT path,name FROM node WHERE repo='r'"))
    return revision, names


def run(cli):
    with tempfile.TemporaryDirectory() as work:
        base = Path(work).resolve()
        root = base / "checkout"
        root.mkdir()
        config = root / "spannercg.json"
        source = root / "main.py"
        db = base / "index.sqlite"
        target = base / "external.cfg"
        missing = base / "absent.cfg"
        marker = "OUTSIDE_PRIVATE_829"
        original = json.dumps({"repoId": "foreign-alias", "unknown": marker}).encode()
        target.write_bytes(original)

        def cmd(explicit, ok):
            argv = [cli, "--db", db]
            if explicit:
                argv += ["--repo", "r"]
            p = subprocess.run([*argv, "index", root], capture_output=True, timeout=30)
            if ok:
                if p.returncode:
                    raise RuntimeError("expected successful native index")
                return json.loads(p.stdout)
            assert p.returncode != 0 and not p.stdout
            for private in (marker, "foreign-alias", str(target), str(missing)):
                assert private.encode() not in p.stderr

        source.write_text("def previous(): return 1\n")
        cmd(True, True)
        def reader():
            return contextlib.closing(sqlite3.connect(db.as_uri() + "?mode=ro", uri=True, isolation_level=None))
        with reader() as pinned, reader() as fresh:
            pinned.execute("BEGIN")
            before = state(pinned)
            assert ("main.py", "previous") in before[1]
            source.write_text("def repaired(): return 2\n")
            with observe_file_access(target) as observed:
                # A detector that was never armed could misleadingly report no reads.
                if observed:
                    assert target.read_bytes() == original and observed()
                for leaf in (target, missing):
                    config.symlink_to(leaf)
                    cmd(False, False)
                    cmd(True, False)  # --repo chooses an ID, not authority to ignore policy.
                    assert state(fresh) == before == state(pinned)
                    assert fresh.execute("SELECT id FROM repo").fetchall() == [("r",)]
                    assert not missing.exists()
                    config.unlink()
                if observed:
                    assert not observed(), "foreign config file was opened, accessed or modified"
            assert target.read_bytes() == original and not missing.exists()
            config.write_text('{"repoId":"r"}\n')
            cmd(False, True)
            after = state(fresh)
            assert after[0] != before[0] and state(pinned) == before
            assert ("main.py", "repaired") in after[1] and ("main.py", "previous") not in after[1]
            pinned.execute("COMMIT")
            assert state(pinned) == after
        return {"old_revision": before[0], "repaired_revision": after[0],
                "linux_foreign_inode_access_events": 0 if observed else None,
                "explicit_and_implicit_refused": True, "old_graph_retained": True,
                "external_bytes_untouched": True, "regular_selector_recovered": True}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--cli", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    a = p.parse_args()
    cli = a.cli.resolve(strict=True)
    with cli.open("rb") as f:
        digest = hashlib.file_digest(f, "sha256").hexdigest()
    result = run(cli)
    result.update(binary_sha256=digest, script_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest())
    a.out.write_text(json.dumps(result, indent=2) + "\n")
