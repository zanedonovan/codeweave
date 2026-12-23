"""Linux public watch counterfactual. This is supplementary, not upstream-body credit."""
import argparse
import contextlib
import ctypes
import hashlib
import json
import os
from pathlib import Path
import signal
import sqlite3
import struct
import subprocess
import sys
import tempfile
import time


def digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def wait_for(check, seconds, what):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if result := check():
            return result
        time.sleep(.045)
    raise AssertionError('timeout waiting for ' + what)


@contextlib.contextmanager
def changes(root):
    """Independent kernel observer. Only this flat temp checkout is being observed."""
    libc = ctypes.CDLL(None, use_errno=True)
    fd = libc.inotify_init1(os.O_NONBLOCK | os.O_CLOEXEC)
    if fd < 0:
        raise OSError(ctypes.get_errno(), 'inotify_init1')
    try:
        # All content/name/metadata mutations, including create/unlink and move.
        if libc.inotify_add_watch(fd, os.fsencode(root), 0xFCE) < 0:
            raise OSError(ctypes.get_errno(), 'inotify_add_watch')

        def drain():
            records = []
            while True:
                try:
                    data = os.read(fd, 65536)
                except BlockingIOError:
                    return records
                start = 0
                while start < len(data):
                    wd, mask, _, size = struct.unpack_from('=iIII', data, start)
                    # Overflow or lost watch cannot prove a quiet directory.
                    if wd < 0 or mask & (0x4000 | 0x8000 | 0x2000):
                        raise AssertionError('lost independent directory observation')
                    records.append((mask, data[start+16:start+16+size].rstrip(b'\0').decode()))
                    start += 16 + size
        yield drain
    finally:
        os.close(fd)


def state(cx):
    revision, = cx.execute("SELECT revision FROM repo WHERE id='r'").fetchone()
    names = {name for (name,) in cx.execute(
        "SELECT name FROM node WHERE repo='r' AND path='main.py' AND name LIKE 'Marker%'")}
    return revision, names


@contextlib.contextmanager
def read(db):
    with contextlib.closing(sqlite3.connect(db.as_uri()+'?mode=ro', uri=True,
                                           isolation_level=None, timeout=1)) as cx:
        cx.execute('BEGIN')
        yield cx


def fresh(db):
    with read(db) as cx:
        return state(cx)


def latest(db, name):
    rev, names = fresh(db)
    return rev if names == {name} else None


def run(cli):
    if sys.platform != 'linux':
        raise ValueError('Linux inotify and POSIX process fixture only')
    with tempfile.TemporaryDirectory() as work:
        area = Path(work).resolve()
        root = area/'checkout'
        root.mkdir()
        config = root/'spannercg.json'
        src = root/'main.py'
        db = area/'graph.sqlite'
        log = area/'watch.log'
        conf_bytes = b'{"repoId":"r"}\n'
        config.write_bytes(conf_bytes)
        assert config.stat().st_nlink == 1
        def put(name): src.write_text(f'def {name}(): return 1\n')
        put('MarkerInitial')
        env = {**os.environ, 'SPANNERCG_NO_WATCH': '0'}
        def cmd(db, *args):
            return [str(cli), '--repo', 'r', '--db', str(db), *map(str, args)]
        args = ('watch', root, '--debounce-ms', '60', '--reconcile-secs', '3600')
        with log.open('wb') as out, changes(root) as drain:
            p = subprocess.Popen(cmd(db, *args), stdout=subprocess.DEVNULL, stderr=out, env=env)
            def logged(text):
                if p.poll() is not None: raise AssertionError('watch process exited prematurely')
                return text in log.read_text()
            try:
                wait_for(lambda: logged('watch ready'), 15, 'native watch subscription')
                with read(db) as pinned:
                    initial = state(pinned)
                    assert initial[1] == {'MarkerInitial'}
                    assert not drain(), 'unexpected startup mutation in checkout'
                    with contextlib.closing(sqlite3.connect(db, timeout=2)) as writer:
                        writer.execute('BEGIN IMMEDIATE')
                        put('MarkerQueued')
                        wait_for(lambda: logged('watch busy; previous revision retained; retry scheduled'),
                                 20, 'real SQLite contention')
                        assert fresh(db) == initial == state(pinned)
                        observed = drain()
                        assert {n for _, n in observed} == {'main.py'}
                        assert any(mask & 0x8 for mask, _ in observed), 'source close-write missing'
                        # The database is OUTSIDE the watched directory. No source touch after this.
                        writer.rollback()
                    queued = wait_for(lambda: latest(db, 'MarkerQueued'), 10, 'queued work after unlock')
                    assert queued != initial[0] and state(pinned) == initial
                    assert not drain(), 'checkout changed again during automatic retry'
                    # Present invalid but single-linked policy: old revision stays queryable.
                    config.write_text('{"include": [\n')
                    put('MarkerRepaired')
                    wait_for(lambda: logged('watch degraded; full repair pending'), 15, 'bounded retry/degraded')
                    assert logged('invalid spannercg.json')
                    assert fresh(db) == (queued, {'MarkerQueued'}) and state(pinned) == initial
                    assert {n for _, n in drain()} == {'main.py','spannercg.json'}
                    # This repair IS an explicit visible checkout event, unlike the retired fixture.
                    config.write_bytes(conf_bytes)
                    assert config.stat().st_nlink == 1
                    repaired = wait_for(lambda: latest(db, 'MarkerRepaired'), 38, 'visible repair')
                    wait_for(lambda: logged('watch recovered'), 3, 'published recovery notification')
                    seen = drain()
                    assert {n for _, n in seen} == {'spannercg.json'} and any(m & 8 for m,_ in seen)
                    assert repaired != queued and state(pinned) == initial
            finally:
                if p.poll() is None: p.send_signal(signal.SIGTERM)
                try: rc = p.wait(timeout=10)
                except subprocess.TimeoutExpired: p.kill(); p.wait(); raise
                if rc: raise AssertionError('watch termination: '+str(rc))
        # Deliberately run a SEPARATE startup on a new DB with an actual linked input.
        test_db = area/'unpublished.sqlite'
        alias = area/'outside-linked-config'
        os.link(config, alias)
        assert config.stat().st_nlink == 2
        q = subprocess.run(cmd(test_db, *args), capture_output=True, timeout=10, env=env)
        assert q.returncode != 0 and b'refusing linked fixed project input' in q.stderr
        assert b'watch ready' not in q.stderr and alias.read_bytes() == conf_bytes
        if test_db.exists():
            with read(test_db) as cx:
                assert cx.execute("SELECT count(*) FROM repo").fetchone() == (0,)
        assert fresh(db) == (repaired, {'MarkerRepaired'})
        return {'platform':sys.platform, 'periodic_reconcile_seconds':3600,
                'initial_revision':initial[0], 'queued_revision':queued, 'repaired_revision':repaired,
                'busy_message_and_old_reader_unchanged':True,
                'directory_mutation_events_during_post_unlock_retry':0,
                'single_link_invalid_config_reached_degraded':True,
                'config_repair_from_checkout_not_outside':True,
                'recovery_observed_in_same_process':True, 'pinned_reader_still_sees_initial_marker':True,
                'separate_linked_config_startup_exit':q.returncode, 'linked_config_published_repos':0}


if __name__ == '__main__':
    a = argparse.ArgumentParser(description=__doc__)
    a.add_argument('--cli', type=Path, required=True)
    a.add_argument('--out', type=Path, required=True)
    opt = a.parse_args()
    cli = opt.cli.resolve(strict=True)
    result = run(cli)
    result.update(cli_sha256=digest(cli), script_sha256=digest(Path(__file__)))
    opt.out.write_text(json.dumps(result, indent=2)+'\n')
