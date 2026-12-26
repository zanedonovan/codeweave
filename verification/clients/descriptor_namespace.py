"""Fresh Linux loopback-only namespace wrapper. Never changes host policy or interfaces."""
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile

LIMIT = 2 * 1024 * 1024


def need(v, message):
    if not v:
        raise ValueError(message)


def net_state(ip):
    def show(*args):
        return json.loads(subprocess.check_output([ip, *args], timeout=10))
    links = show("-j", "link", "show")
    need([x["ifname"] for x in links] == ["lo"], "non-loopback interface")
    routes = []
    for family in ("-4", "-6"):
        rows = show(family, "-j", "route", "show", "table", "all")
        need(all(x.get("dev") == "lo" and x.get("dst") not in
                 (None, "default", "0.0.0.0/0", "::/0") for x in rows), "nonlocal route")
        routes.extend(rows)
    return {"links": ["lo"], "routes": routes}


# The actual runner and all its descendants must have no capabilities.
DROP_CODE = """import os,runpy,sys
s=dict(x.split(':',1) for x in open('/proc/self/status') if ':' in x)
if not (all(int(s[k].strip(),16)==0 for k in ('CapEff','CapPrm','CapBnd','CapAmb','CapInh'))
        and s['NoNewPrivs'].strip()=='1' and os.readlink('/proc/self/ns/net')==sys.argv[1]):
    raise SystemExit('namespace capability drop not proved')
sys.argv=sys.argv[2:]
runpy.run_path(sys.argv[0],run_name='__main__')
"""


def main():
    host_ns, runner, candidate, expected = sys.argv[1:]
    namespace = os.readlink("/proc/self/ns/net")
    need(namespace != host_ns, "fresh network namespace required")
    ip = Path("/usr/sbin/ip").resolve(strict=True)
    setpriv = Path("/usr/bin/setpriv").resolve(strict=True)
    before = net_state(ip)  # Failure here forbids any daemon or interface change.
    subprocess.run([ip, "link", "set", "dev", "lo", "up"], check=True, timeout=10)
    ready = net_state(ip)
    # Private positive control: only loopback, no external connection attempt.
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as listener:
        listener.bind(("127.0.0.1", 0))
        listener.listen(1)
        listener.settimeout(3)
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as client:
            client.settimeout(3)
            client.connect(listener.getsockname())
            with listener.accept()[0] as accepted:
                client.sendall(b"fixture")
                need(accepted.recv(7) == b"fixture", "private loopback control failed")
    argv = [setpriv, "--bounding-set=-all", "--inh-caps=-all", "--ambient-caps=-all",
            "--no-new-privs", sys.executable, "-I", "-S", "-c", DROP_CODE,
            namespace, runner, candidate, "--expected-sha256", expected]
    # The outer supervisor imposes a hard per-file limit large enough for the
    # native executable copy. Here impose the smaller accepted report extent.
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        child = subprocess.run(argv, stdout=out, stderr=err, timeout=420)
        out.seek(0)
        err.seek(0)
        stdout, stderr = out.read(LIMIT + 1), err.read(LIMIT + 1)
    need(len(stdout) <= LIMIT and len(stderr) <= LIMIT, "oversized isolated observation")
    after = net_state(ip)
    need(after == ready, "network namespace state changed")
    if child.returncode:
        # Diagnostic output is private and bounded; no user credentials in the
        # environment or real profile. The outer receipt remains rejected.
        sys.stderr.buffer.write(stderr)
        raise SystemExit(child.returncode or 1)
    need(not stderr, "unexpected verifier stderr")
    print(json.dumps({"host_namespace": host_ns, "network_namespace": namespace,
                      "before": before, "ready": ready, "after": after,
                      "local_control": True, "capabilities_dropped": True,
                      "runner_rc": 0, "result": json.loads(stdout)}, sort_keys=True))


if __name__ == "__main__":
    main()
