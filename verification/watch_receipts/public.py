"""Actual daemon and official rmcp bridge: bounded watcher observation, not freshness proof."""
import hashlib
import json
import os
import re
import secrets
import signal
import sqlite3
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "mcp_scope"))
from ordered import exchange

cli = Path(sys.argv[1]).resolve()
out = Path(sys.argv[2]).resolve()
checks = {}
def sha(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()
body_hash = sha(cli)
def ck(key, value):
    if key in checks:
        raise ValueError("duplicate control")
    checks[key] = bool(value)
    assert value, key
def poll(f, predicate, seconds=25):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        x = f()
        if predicate(x):
            return x
        time.sleep(.15)
    raise AssertionError("condition not observed")

def exercise(retain):
    with tempfile.TemporaryDirectory() as w:
        t = Path(w).resolve()
        home = t / "home"; home.mkdir()
        root = t / "watched"; root.mkdir()
        other = t / "sibling"; other.mkdir()
        db = t / "facts.db"
        log = t / "daemon.log"
        env = {k:v for k,v in os.environ.items() if not k.startswith(("SPANNERCG_","CODEWEAVE_"))}
        env.update(HOME=str(home),XDG_CONFIG_HOME=str(home/"cfg"),XDG_CACHE_HOME=str(home/"cache"))
        env.setdefault("LLVM_PROFILE_FILE",str(t/"test-%m-%p.profraw"))
        f = root/"tracked.ts";f.write_text('export function entry() { return "oldMarker"; }\n')
        gone = root/"gone.ts";gone.write_text("export function removedBeforeDaemon(){return 1;}\n")
        (other/"peer.ts").write_text("export function peerMarker(){return 2;}\n")
        store = ["--store-source"] if retain else []
        def check(k,v):ck(("retained " if retain else "metadata ")+k,v)
        def cmd(repo,*args):
            return json.loads(subprocess.check_output([cli,"--db",db,"--repo",repo,"--json",*args],cwd=t,env=env,stderr=subprocess.PIPE,timeout=70))
        cmd("one","index",root,*store)
        cmd("two","index",other)
        gone.unlink()
        tf=t/"token";tf.write_text(secrets.token_urlsafe(34));tf.chmod(0o600)
        def read(argv,repo="one",q="entry",tool="explore"):
            frames=[{"id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"observations","version":"1"}}},{"method":"notifications/initialized","params":{}},{"id":2,"method":"tools/list","params":{}},{"id":3,"method":"tools/call","params":{"name":"spannercg_"+tool,"arguments":{"repo":repo,"query":q}}}]
            init,catalog,reply=exchange(argv,frames,env=env,cwd=t)
            assert init["result"]["protocolVersion"]=="2025-11-25"
            assert [r["name"] for r in catalog["result"]["tools"]]==["spannercg_explore"]
            r=reply.get("result",{})
            meta=r.get("_meta",{}).get("codeweave/watch")
            payload=json.loads(r["content"][0]["text"]) if r and not r.get("isError") else None
            if payload is not None:
                assert len(r["content"][0]["text"].encode())<=payload["outputByteBudget"]
            if meta is not None:
                assert len(json.dumps(meta).encode())<=512 and meta["observationIsNotFreshnessProof"]
                assert "tracked.ts" not in json.dumps(meta) and "watched" not in json.dumps(meta)
            return payload,meta,reply
        check("ordinary stdio has no observation",read([cli,"--db",db,"serve","--mcp"])[1] is None)
        with log.open("wb") as err:
            proc=subprocess.Popen([cli,"--db",db,"--repo","one","daemon",root,*store,"--listen","127.0.0.1:0","--token-file",tf,"--debounce-ms","3000","--reconcile-secs","300"],env=env,cwd=t,stdout=subprocess.DEVNULL,stderr=err,start_new_session=True)
            try:
                poll(lambda:log.read_text(),lambda s:"watch ready" in s and re.search(r"http://127\.0\.0\.1:\d+/mcp",s),30)
                url=re.search(r"http://127\.0\.0\.1:\d+/mcp",log.read_text())[0]
                argv=[cli,"connect","--url",url,"--token-file",tf]
                current=lambda:read(argv)
                initial=current()
                check("initial reconciliation really removed old declaration",read(argv,q="removedBeforeDaemon")[0]["nodes"]==[])
                check("watched repo receipt initially present",initial[1] is not None)
                check("no sibling receipt",read(argv,"two","peerMarker")[1] is None)
                check("no unknown repository receipt",read(argv,"absent")[1] is None)
                disabled=read(argv,tool="status")
                check("disabled grant stays denied",disabled[1] is None and "error" in disabled[2])
                rev=initial[0]["revision"]
                f.write_text('export function entry() { return "newMarker"; }\n')
                pending=poll(current,lambda x:x[1] and (x[1]["namedPending"] not in (0,None) or x[1]["fullReconcilePending"]),2.8)
                body=json.dumps(pending[0])
                check("actual pending retains prior indexed revision",pending[0]["revision"]==rev and "newMarker" not in body and ("oldMarker" in body)==retain)
                new=poll(current,lambda x:x[0]["revision"]!=rev and x[1]["namedPending"]==0 and not x[1]["publicationRunning"] and not x[1]["fullReconcilePending"])
                check("publication retained versus withheld source",("newMarker" in json.dumps(new[0]))==retain)
                if retain:
                    rev=new[0]["revision"]
                    with sqlite3.connect(db,timeout=1,isolation_level=None) as locker:
                        locker.execute("BEGIN IMMEDIATE")
                        f.write_text('export function entry() { return "retryMarker"; }\n')
                        failure=poll(current,lambda x:x[1] and x[1]["retryPending"],22)
                        check("real contention retains prior indexed revision",failure[0]["revision"]==rev and "retryMarker" not in json.dumps(failure[0]))
                        locker.execute("ROLLBACK")
                    repaired=poll(current,lambda x:x[0]["revision"]!=rev and not x[1]["retryPending"] and not x[1]["publicationRunning"])
                    check("retry recovers published source","retryMarker" in json.dumps(repaired[0]))
                    new=repaired
                f.unlink()
                poll(current,lambda x:x[0]["nodes"]==[] and x[0]["revision"]!=new[0]["revision"])
                check("real deletion reconciles to zero files",cmd("one","status")["counts"]["files"]==0)
            finally:
                proc.send_signal(signal.SIGTERM)
                proc.wait(timeout=15)

exercise(True)
exercise(False)
ck("binary unchanged",sha(cli)==body_hash)
out.write_text(json.dumps({"binary_sha256":body_hash,"runner_sha256":sha(Path(__file__)),"checks":checks,"scope":"Live OS events, actual daemon and official rmcp bridge; observation metadata, not freshness proof."},indent=2)+"\n")
print(f"{sum(checks.values())}/{len(checks)}")
