"""Opt-in Linux-owned process receipts for the existing entrypoint driver."""
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import selectors
import stat
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
_spec = importlib.util.spec_from_file_location('entrypoint_ownership', ROOT/'verification/quality/coverage.py')
COVER = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(COVER)
CONTRACT = COVER.CLI_ENTRYPOINTS
MAX_LINE = 2_097_154


def need(ok, message):
    if not ok:
        raise ValueError(message)


def inventory(root):
    # The only extra decoy leaf is the deliberately generated archive directory.
    need(root.resolve() == root and (root/'project').resolve() == root/'project'
         and (root/'decoy').resolve() == root/'decoy', 'noncanonical entrypoint fixture roots')
    need({p.name for p in (root/'project').iterdir()} == {'a.ts'}
         and {p.name for p in (root/'decoy').iterdir()} in ({'b.ts'}, {'b.ts','.spannercg'}),
         'unexpected authored fixture roster')
    result = {}
    for relative in CONTRACT.FIXTURES:
        path = root / relative
        need(path.parent.resolve() == path.parent, 'noncanonical entrypoint fixture directory')
        fields = ('st_dev','st_ino','st_mode','st_nlink','st_size','st_mtime_ns','st_ctime_ns')
        def identity(info):
            return tuple(getattr(info, key) for key in fields)
        initial = path.lstat()
        need(stat.S_ISREG(initial.st_mode) and initial.st_nlink == 1 and 0 < initial.st_size <= 1024,
             'unsafe entrypoint fixture leaf')
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
        with os.fdopen(fd, 'rb') as f:
            need(identity(os.fstat(f.fileno())) == identity(initial), 'changed entrypoint fixture')
            data = f.read(1025)
            need(len(data) == initial.st_size and identity(os.fstat(f.fileno())) == identity(initial)
                 and identity(path.lstat()) == identity(initial), 'changed entrypoint fixture while hashing')
        result[relative] = dict(sha256=hashlib.sha256(data).hexdigest(), bytes=len(data))
    need(result == CONTRACT.FIXTURES, 'entrypoint fixture bytes differ')
    return result


def source_hashes():
    return {p: COVER.digest(ROOT/p) for p in (CONTRACT.DRIVER, *CONTRACT.SUPPORT)}


class Tracker:
    def __init__(self, binary):
        COVER.enter_subreaper()
        self.binary = str(binary)
        self.processes = []
        self.sources = source_hashes()

    def start(self, command, **kwargs):
        need(os.fspath(command[0]) == self.binary, 'unexpected entrypoint executable')
        COVER.require_childless()
        proc = subprocess.Popen(command, **kwargs)
        try:
            identity, fd = COVER.child_pidfd(proc.pid)
        except BaseException:
            proc.wait(timeout=10)
            raise
        return proc, fd, identity

    def finish(self, proc, fd):
        try:
            if proc.returncode is None:
                COVER.kill_pidfd(fd)
                proc.wait(timeout=10)
            need(proc.returncode is not None, 'entrypoint leader not reaped')
        finally:
            os.close(fd)
        drained, adopted = COVER.drain_adopted()
        need(drained and adopted == [], 'entrypoint child drain not exact')
        COVER.require_childless()

    def record(self, identity, role, rc, request_ids=(), reply_ids=()):
        index = len(self.processes)
        need(index < len(CONTRACT.ROSTER) and CONTRACT.ROSTER[index] == (role, rc)
             and all(r['pid'] != identity['pid'] for r in self.processes), 'entrypoint direct role/rc drift')
        self.processes.append(dict(index=index, **identity, role=role, rc=rc, owned_drain=True,
            adopted=[], stdin_eof=True, stdout_eof=True, request_ids=list(request_ids), reply_ids=list(reply_ids)))

    def cli(self, command, *, cwd, env):
        proc, fd, identity = self.start(command, cwd=cwd, env=env, stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        try:
            stdout, stderr = proc.communicate(input=b'', timeout=30)
        except subprocess.TimeoutExpired:
            COVER.kill_pidfd(fd)
            proc.communicate(timeout=10)
            raise
        finally:
            self.finish(proc, fd)
        need(proc.stdin.closed and proc.stdout.closed and proc.stderr.closed, 'unobserved CLI pipe EOF')
        self.record(identity, 'cli', proc.returncode)
        return subprocess.CompletedProcess(command, proc.returncode, stdout, stderr)

    def popen(self, command, *, stdin, stdout, stderr, env, cwd, bufsize):
        need(stdin == stdout == stderr == subprocess.PIPE and bufsize == 0,
             'unexpected ordered entrypoint process contract')
        return WireProcess(self, command, env, cwd)

    def receipt(self, initial, final):
        need(self.sources == source_hashes(), 'entrypoint harness changed')
        CONTRACT.direct_processes(self.processes)
        need(initial == final == CONTRACT.FIXTURES, 'entrypoint source fixture drift')
        return dict(coverage_harness_sha256=self.sources, fixture_sha256=initial,
                    fixture_sha256_after=final, processes=self.processes, scope=CONTRACT.SCOPE)


class WireInput:
    def __init__(self, pipe):
        self.pipe = pipe
        self.ids = []
        self.methods = []
        self.eof = False

    def write(self, data):
        need(data.endswith(b'\n') and len(data) <= 8192, 'invalid ordered request wire')
        frame = json.loads(data)
        n = self.pipe.write(data)
        need(n == len(data), 'partial ordered request')
        self.ids.append(frame.get('id')); self.methods.append(frame.get('method'))
        return n

    def flush(self):
        self.pipe.flush()

    def close(self):
        self.pipe.close(); self.eof = True


class WireOutput:
    def __init__(self, pipe):
        self.pipe = pipe
        self.ids = []

    def fileno(self):
        return self.pipe.fileno()

    def readline(self, limit):
        need(limit == MAX_LINE, 'changed ordered reply cap')
        deadline = time.monotonic() + 12
        data = bytearray()
        with selectors.DefaultSelector() as selector:
            selector.register(self.pipe, selectors.EVENT_READ)
            while len(data) < limit:
                left = deadline - time.monotonic()
                if left <= 0 or not selector.select(left):
                    raise TimeoutError('partial ordered reply timeout')
                chunk = os.read(self.pipe.fileno(), min(4096, limit-len(data)))
                if not chunk:
                    break
                data.extend(chunk)
                if b'\n' in chunk:
                    need(data.endswith(b'\n') and data.count(b'\n') == 1, 'unsolicited ordered reply')
                    break
        need(data.endswith(b'\n') and len(data) < limit, 'incomplete ordered reply')
        self.ids.append(json.loads(data).get('id'))
        return bytes(data)

    def finish(self):
        with selectors.DefaultSelector() as selector:
            selector.register(self.pipe, selectors.EVENT_READ)
            need(bool(selector.select(2)) and os.read(self.pipe.fileno(), 4096) == b'',
                 'ordered stdout EOF not observed')


class WireProcess:
    """Popen boundary for the unchanged ordered exchange body."""
    def __init__(self, tracker, command, env, cwd):
        self.tracker = tracker
        # The existing helper never consumes stderr; hold it without risking
        # a pipe deadlock during negotiated replies.
        self.stderr_file = tempfile.TemporaryFile()
        self.proc, self.fd, self.identity = tracker.start(command, cwd=cwd, env=env,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.stderr_file, bufsize=0)
        self.stdin = WireInput(self.proc.stdin)
        self.stdout = WireOutput(self.proc.stdout)
        self.finished = False

    def poll(self):
        return self.proc.poll()

    def kill(self):
        if self.proc.returncode is None:
            COVER.kill_pidfd(self.fd)

    def wait(self, timeout=None):
        if self.finished:
            return self.proc.returncode
        self.proc.wait(timeout=10 if timeout is None else timeout)
        self.finished = True
        try:
            self.tracker.finish(self.proc, self.fd)
            self.stdout.finish()
            need(self.stdin.eof and self.stdin.ids == CONTRACT.REQUEST_IDS
                 and self.stdin.methods == ['initialize','notifications/initialized','tools/list',
                                              'tools/call','tools/call','tools/call']
                 and self.stdout.ids == CONTRACT.REPLY_IDS, 'incomplete ordered frame roster')
            self.tracker.record(self.identity, 'mcp', self.proc.returncode, self.stdin.ids, self.stdout.ids)
            return self.proc.returncode
        finally:
            for fd in (self.proc.stdin, self.proc.stdout, self.stderr_file):
                if not fd.closed:
                    fd.close()
