#!/usr/bin/env python3
"""Actual installed direct descriptors and one live daemon; no vendor clients or real profiles."""
import argparse
from contextlib import ExitStack, contextmanager, closing
import hashlib
import json
import os
from pathlib import Path
import re
import select
import sqlite3
import stat
import subprocess
import tempfile
import time
import tomllib

CLIENTS = {
    "codex": ".codex/config.toml",
    "pi": ".pi/agent/mcp.json",
    "antigravity": ".gemini/antigravity/mcp_config.json",
}
# CLI repository IDs are intentionally simple; paths, rather than repo IDs, contain spaces.
REPO = "billing-fixture"
PEER = "peer-fixture"
LIMIT = 1024 * 1024
REPLY_LIMIT = 2 * LIMIT
BINARY_LIMIT = 512 * LIMIT


def need(value, message):
    if not value:
        raise ValueError(message)


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def unique(pairs):
    result = {}
    for key, value in pairs:
        need(key not in result, "duplicate JSON key")
        result[key] = value
    return result


def stamp(st):
    return st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns, st.st_ctime_ns, st.st_nlink


@contextmanager
def held(path, limit, *, own=False):
    """Ordinary fixed file, held and rechecked; callers choose only private fixture paths."""
    with os.fdopen(os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK), "rb") as f:
        before = os.fstat(f.fileno())
        need(stat.S_ISREG(before.st_mode) and before.st_nlink == 1
             and 0 <= before.st_size <= limit, "unsafe held file")
        if own:
            need(before.st_uid == os.geteuid(), "foreign config owner")
        need(stamp(path.lstat()) == stamp(before), "changed named file")
        yield f, before.st_size
        need(stamp(os.fstat(f.fileno())) == stamp(before)
             and stamp(path.lstat()) == stamp(before), "held file changed")


def verify_binary(path, expected):
    with held(path, BINARY_LIMIT, own=True) as (f, size):
        need(size > 0 and hashlib.file_digest(f, "sha256").hexdigest() == expected,
             "verified binary changed")


def copy_binary(source, private, expected):
    need(re.fullmatch(r"[a-f0-9]{64}", expected), "invalid trusted binary digest")
    copied = hashlib.sha256()
    with held(source, BINARY_LIMIT) as (f, size), private.open("xb") as out:
        need(size > 0, "empty binary")
        remaining = size
        while remaining:
            chunk = f.read(min(remaining, LIMIT))
            need(chunk, "truncated binary")
            out.write(chunk)
            copied.update(chunk)
            remaining -= len(chunk)
        need(not f.read(1) and copied.hexdigest() == expected, "wrong binary bytes")
    private.chmod(0o700)
    verify_binary(private, expected)


def load_config(path, client):
    with held(path, LIMIT, own=True) as (f, size):
        raw = f.read(LIMIT + 1)
        need(len(raw) == size, "changed config byte length")
    return (tomllib.loads(raw.decode("utf-8")) if client == "codex"
            else json.loads(raw, object_pairs_hook=unique))


def managed_entry(path, client):
    config = load_config(path, client)
    need(isinstance(config, dict), "config must be an object")
    key = "mcp_servers" if client == "codex" else "mcpServers"
    servers = config.get(key, {})
    need(isinstance(servers, dict), "server table must be an object")
    return servers.get("codeweave")


def descriptor(path, client, binary, db, repo, expected_sha):
    entry = managed_entry(path, client)
    wanted = ["--db", str(db), "--repo", repo, "serve", "--mcp"]
    need(isinstance(entry, dict) and set(entry) == {"command", "args"}
         and entry["command"] == str(binary) and entry["args"] == wanted,
         "unexpected or absent managed launcher")
    verify_binary(binary, expected_sha)
    return [entry["command"], *entry["args"]]


class Rpc:
    """Bounded newline-delimited rmcp protocol against our exact allowed executable."""
    def __init__(self, process):
        self.p = process
        self.i = 0
        self.pending = bytearray()

    def frame(self, method, params, *, notify=False):
        frame = {"jsonrpc": "2.0", "method": method, "params": params}
        if not notify:
            self.i += 1
            frame["id"] = self.i
        self.p.stdin.write(json.dumps(frame).encode() + b"\n")
        self.p.stdin.flush()
        if notify:
            return
        deadline = time.monotonic() + 15
        while b"\n" not in self.pending:
            remaining = deadline - time.monotonic()
            need(remaining > 0 and bool(select.select([self.p.stdout], [], [], remaining)[0]),
                 "MCP reply timed out")
            chunk = os.read(self.p.stdout.fileno(), min(65536, REPLY_LIMIT + 1 - len(self.pending)))
            need(chunk, "MCP reply ended early")
            self.pending.extend(chunk)
            need(len(self.pending) <= REPLY_LIMIT, "MCP reply exceeds limit")
        line, _, self.pending = self.pending.partition(b"\n")
        reply = json.loads(line)
        need(reply.get("jsonrpc") == "2.0" and reply.get("id") == self.i
             and "error" not in reply and "result" in reply, "MCP reply mismatch")
        return reply["result"]

    def explore(self):
        value = self.frame("tools/call", {
            "name": "spannercg_explore", "arguments": {"query": "invoice", "maxFiles": 2},
        })
        need(not value.get("isError"), "Explore tool refused")
        return json.loads(value["content"][0]["text"])


def drain(p):
    if p.poll() is None:
        p.terminate()
        try:
            p.wait(timeout=5)
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait(timeout=5)


@contextmanager
def session(argv, env, cwd, log):
    with log.open("xb") as err, subprocess.Popen(
        argv, env=env, cwd=cwd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        stderr=err, bufsize=0,
    ) as p:
        rpc = Rpc(p)
        try:
            hello = rpc.frame("initialize", {
                "protocolVersion": "2025-06-18", "capabilities": {},
                "clientInfo": {"name": "isolated-descriptor-check", "version": "1"},
            })
            need(hello["protocolVersion"] == "2025-06-18", "unexpected MCP protocol")
            rpc.frame("notifications/initialized", {}, notify=True)
            tools = rpc.frame("tools/list", {})
            need([x["name"] for x in tools["tools"]] == ["spannercg_explore"],
                 "unexpected default tool surface")
            yield rpc
            p.stdin.close()
            need(p.wait(timeout=10) == 0, "MCP process did not drain normally")
        finally:
            drain(p)


def wait_for(get, accepts, why, seconds=30):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        value = get()
        if accepts(value):
            return value
        time.sleep(0.05)
    raise RuntimeError(why)


def revision(db, repo):
    with closing(sqlite3.connect(db.as_uri() + "?mode=ro", uri=True, timeout=1)) as c:
        rows = c.execute("SELECT revision FROM repo WHERE id=?", (repo,)).fetchall()
    need(len(rows) == 1 and isinstance(rows[0][0], str), "missing exact archive revision")
    return rows[0][0]


def check_explore(value, expected_revision, marker):
    need(value["revision"] == expected_revision
         and value["revisions"] == {REPO: expected_revision}, "wrong default archive/repo revision")
    nodes = [n for n in value["nodes"] if n["name"].startswith("invoice_")]
    need(len(nodes) == 1 and nodes[0]["name"] == "invoice_" + marker
         and nodes[0]["filePath"] == "billing.py", "wrong current symbol")
    code = nodes[0]["code"]
    need(code["available"] and f'return "{marker}"' in code["text"],
         "mixed or missing retained source")
    need("invoice_DECOY" not in json.dumps(value), "ambient decoy selected")


def run(source, expected_sha):
    checks = []

    def checked(label, value):
        need(value and label not in checks, label)
        checks.append(label)

    with tempfile.TemporaryDirectory(prefix="cw-descriptor-lifecycle-") as work:
        root = Path(work).resolve(strict=True)
        home, cwd, checkout, decoy, control, installed = [
            root / name for name in ("home", "unrelated cwd", "checkout", "decoy", "control", "installed bin")
        ]
        for p in (home, cwd, checkout, decoy, control, installed):
            p.mkdir(mode=0o700)
        scratch = root / "scratch"
        scratch.mkdir(mode=0o700)
        binary = installed / "codeweave"
        copy_binary(source, binary, expected_sha)
        db, peer_db = root / "graph db.sqlite", root / "decoy db.sqlite"
        env = {
            "HOME": str(home), "PATH": os.defpath, "LANG": "C.UTF-8",
            "XDG_CONFIG_HOME": str(home / "cfg"), "XDG_CACHE_HOME": str(home / "cache"),
            "TMPDIR": str(scratch), "DO_NOT_TRACK": "1", "SPANNERCG_NO_UPDATE_CHECK": "1",
            # Deliberately wrong ambient defaults; generated explicit argv must win.
            "SPANNERCG_DB": str(peer_db), "SPANNERCG_REPO": PEER,
        }

        def cli(*args, archive=db, repo=REPO):
            verify_binary(binary, expected_sha)
            result = subprocess.run(
                [str(binary), "--db", str(archive), "--repo", repo, *map(str, args)],
                env=env, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=30,
            )
            need(result.returncode == 0 and len(result.stdout) <= REPLY_LIMIT,
                 "fixture CLI failed: " + str(args[0]))
            return json.loads(result.stdout)

        def publish_source(marker):
            (checkout / "billing.py").write_text(f'def invoice_{marker}():\n    return "{marker}"\n')

        (decoy / "billing.py").write_text('def invoice_DECOY():\n    return "DECOY"\n')
        cli("index", decoy, "--store-source", archive=peer_db, repo=PEER)
        peer_before = revision(peer_db, PEER)
        publish_source("ALPHA")
        token = root / "token"
        with token.open("x") as f:
            f.write("isolated-fixture-read-token-012345678901234567890123456789")
        token.chmod(0o600)
        daemon_argv = [
            str(binary), "--db", str(db), "--repo", REPO, "daemon", str(checkout),
            "--listen", "127.0.0.1:0", "--token-file", str(token), "--control-dir", str(control),
            "--store-source", "--debounce-ms", "75", "--reconcile-secs", "3600",
        ]
        daemon_log = root / "daemon.log"
        with daemon_log.open("xb") as log, subprocess.Popen(
            daemon_argv, env=env, cwd=cwd, stdout=subprocess.DEVNULL, stderr=log,
        ) as daemon:
            try:
                def readiness():
                    need(daemon.poll() is None, "daemon exited before ready")
                    need(daemon_log.stat().st_size <= REPLY_LIMIT, "daemon log exceeds limit")
                    return daemon_log.read_text()
                wait_for(readiness, lambda s: "watch ready" in s and
                         re.search(r"http://127\.0\.0\.1:\d+/mcp", s), "daemon did not become ready")
                owner = cli("daemon-status", "--control-dir", control)
                need(owner["state"] == "ready" and owner["verifiedGeneration"] and owner["repo"] == REPO,
                     "wrong daemon owner generation")
                run_id = owner["runId"]
                need(re.fullmatch(r"[a-f0-9]{32}", run_id), "invalid owner generation id")
                rev_a = revision(db, REPO)
                checked("daemon ready on private fixture graph", bool(rev_a))

                profiles = {}
                for client, relative in CLIENTS.items():
                    profile = home / client
                    profile.mkdir(mode=0o700)
                    target = profile / relative
                    spec = ["--client", client, "--profile-root", profile]
                    plan = cli("prepare-client-dir", *spec)
                    need(plan["config"] == str(target) and plan["configWritten"] is False
                         and not target.parent.exists(), "profile preview changed filesystem")
                    made = cli("prepare-client-dir", *spec, "--apply")
                    need(made["config"] == str(target) and made["configWritten"] is False
                         and target.parent.is_dir() and not target.exists(), "profile preparation mismatch")
                    # An inert sibling setting is intentionally not an executable descriptor.
                    marker = "unchanged-private-fixture-setting"
                    if client == "codex":
                        target.write_text(f'[fixture]\nmarker = "{marker}"\n')
                    else:
                        target.write_text(json.dumps({"fixture": {"marker": marker}}))
                    target.chmod(0o600)
                    original = load_config(target, client)
                    raw = target.read_bytes()
                    args = ["--client", client, "--target", target]
                    need(cli("install", *args)["changeNeeded"] is True and target.read_bytes() == raw,
                         "install preview changed config")
                    need(cli("install", *args, "--apply")["written"] is True, "install failed")
                    entry = descriptor(target, client, binary, db, REPO, expected_sha)
                    need(load_config(target, client)["fixture"] == original["fixture"],
                         "unrelated config changed")
                    checked(client + " installed exact direct descriptor", bool(entry))
                    profiles[client] = (target, args, original)

                with ExitStack() as stack:
                    sessions = {}
                    for client, (target, _, _) in profiles.items():
                        # Read the actual saved descriptor again; never construct a replacement argv.
                        argv = descriptor(target, client, binary, db, REPO, expected_sha)
                        sessions[client] = stack.enter_context(session(argv, env, cwd, root / (client + ".log")))
                        check_explore(sessions[client].explore(), rev_a, "ALPHA")
                        checked(client + " same live session sees initial revision", True)

                    publish_source("BRAVO")
                    rev_b = wait_for(lambda: revision(db, REPO), lambda r: r != rev_a,
                                     "watcher did not publish edited fixture")
                    for client, rpc in sessions.items():
                        check_explore(rpc.explore(), rev_b, "BRAVO")
                        checked(client + " existing session sees watcher publication", True)

                    for client, (target, args, original) in profiles.items():
                        need(cli("uninstall", *args, "--apply")["written"] is True,
                             "uninstall failed")
                        need(managed_entry(target, client) is None and
                             load_config(target, client) == original, "uninstall changed unrelated settings")
                        try:
                            descriptor(target, client, binary, db, REPO, expected_sha)
                        except ValueError as ex:
                            need(str(ex) == "unexpected or absent managed launcher", "wrong refusal")
                        else:
                            raise ValueError("uninstalled descriptor still launches")
                        # A disk configuration edit is not a request to stop an existing process.
                        check_explore(sessions[client].explore(), rev_b, "BRAVO")
                        checked(client + " no future descriptor; existing session unaffected", True)
                checked("uninstall preserves archive and ambient decoy",
                        revision(db, REPO) == rev_b and revision(peer_db, PEER) == peer_before)
                cli("daemon-stop", "--control-dir", control, "--run-id", run_id, "--yes", "--wait-secs", "10")
                checked("exact private owner daemon drained", daemon.wait(timeout=15) == 0)
            finally:
                drain(daemon)
        verify_binary(binary, expected_sha)
        checked("private verified executable unchanged", True)
    return {
        "subject_sha256": expected_sha, "harness_sha256": digest(Path(__file__)),
        "checks": checks, "scope": "synthetic direct client descriptors and actual local daemon only",
        "vendor_clients_invoked": False, "model_or_login": False,
        "operational_94_credit": 0, "raw_original_credit": 0,
    }


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("binary", type=Path, help="ordinary exact local or verified installed binary")
    p.add_argument("--expected-sha256", required=True, help="independently pinned executable digest")
    a = p.parse_args()
    need(a.binary.is_absolute() and a.binary == a.binary.resolve(strict=True),
         "binary must be a physical absolute path")
    print(json.dumps(run(a.binary, a.expected_sha256), indent=2))
