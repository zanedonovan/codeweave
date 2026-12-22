#!/usr/bin/env python3
"""POSIX foreground daemon: ordinary publication, authorized archive, lease, restart."""
import argparse
import contextlib
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import signal
import subprocess
import tempfile
import time
import urllib.error
import urllib.request


def wait(fn, label, timeout=15):
    until = time.monotonic() + timeout
    while time.monotonic() < until:
        result = fn()
        if result:
            return result
        time.sleep(0.06)
    raise RuntimeError(f'timed out: {label}')


def read_endpoint(url, token, *, query=None):
    if query is None:
        route, data = '/dashboard', None
    else:
        name, args = query
        route = '/mcp'
        data = json.dumps({'jsonrpc':'2.0','id':1,'method':'tools/call',
                           'params':{'name':'spannercg_' + name, 'arguments':args}}).encode()
    q = urllib.request.Request(url + route, data=data, headers={'Authorization': 'Bearer ' + token,
             'Accept':'application/json, text/event-stream','Content-Type':'application/json'})
    try:
        r = urllib.request.urlopen(q, timeout=3)
    except urllib.error.HTTPError as e:
        r = e
    with r:
        return r.status, r.read(1 << 20).decode()


def result(status, body):
    assert status == 200
    reply=json.loads(body)['result']
    assert reply['isError'] is False
    return json.loads(reply['content'][0]['text'])


def checked_read(url, token, marker):
    code, html = read_endpoint(url, token)
    assert code == 200 and '<td>' + marker + '</td>' in html, (code, html[:200])
    code, body = read_endpoint(url, token, query=('explore', {'query':'marker'}))
    v=result(code,body)
    assert v['repo']==marker and any(n['repo']==marker and n['name'].startswith('marker_') for n in v['nodes'])


def refused(url, token, *hidden):
    code, html = read_endpoint(url, token)
    assert code != 200 and not any(x in html for x in hidden), (code, html[:200])
    for name,args in [('explore',{'query':'marker'})]:
        code, body = read_endpoint(url, token, query=(name,args))
        assert not any(x in body for x in hidden), (code, body[:200])
        assert code >= 400 or '"isError":true' in body or '"error":{' in body, (code, body[:200])


def contents(directory):
    # Includes main database, WAL, SHM and lease when present. No DB open while hashing.
    return {p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in directory.iterdir() if p.is_file()}


@contextlib.contextmanager
def daemon(bin_, directory, source, repo, root):
    key = secrets.token_urlsafe(34)
    with tempfile.NamedTemporaryFile(dir=root, mode='w') as t, tempfile.NamedTemporaryFile(dir=root) as log:
        t.write(key); t.flush()
        argv = [bin_,'--db',directory/'db','--repo',repo,'daemon',source,'--dashboard',
                '--listen','127.0.0.1:0','--token-file',t.name,'--debounce-ms','40','--reconcile-secs','1']
        with subprocess.Popen(argv,stdout=subprocess.DEVNULL,stderr=log,
             env={**os.environ,'SPANNERCG_NO_WATCH':'0'}) as p:
            try:
                def ready():
                    if p.poll() is not None:
                        raise AssertionError('daemon startup: ' + Path(log.name).read_text()[-600:])
                    s=Path(log.name).read_text()
                    match=re.search(r'read-only MCP endpoint (http://127\.0\.0\.1:[0-9]+)/mcp',s)
                    return match[1] if match and 'watch ready' in s else None
                url = wait(ready,'startup')
                yield url,key,Path(log.name)
            finally:
                if p.poll() is None:
                    p.send_signal(signal.SIGTERM)
                try:
                    code = p.wait(timeout=8)
                except subprocess.TimeoutExpired:
                    p.kill();p.wait();raise
                assert code == 0, (code,Path(log.name).read_text()[-600:])


def run(bin_):
    with tempfile.TemporaryDirectory() as tmp:
        root=Path(tmp); active=root/'active'; other=root/'other'; saved=root/'saved'
        for p in [active,other,root/'src-a',root/'src-b']:p.mkdir()
        a,b=root/'src-a/a.py',root/'src-b/b.py'
        a.write_text('def marker_alpha(): pass\n')
        b.write_text('def marker_beta(): pass\n')
        alpha,beta='alpha_archive','beta_other_archive'
        subprocess.run([bin_,'--db',other/'db','--repo',beta,'index',b.parent],check=True,
                       stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        before=contents(other)
        with daemon(bin_,active,a.parent,alpha,root) as (url,token,log):
            checked_read(url,token,alpha)
            a.write_text('def marker_alpha(): pass\ndef after_regular_publication(): pass\n')
            def updated():
                code,body=read_endpoint(url,token,query=('explore',{'query':'after_regular_publication'}))
                return any(n['filePath']=='a.py' and n['name']=='after_regular_publication' and n['repo']==alpha
                           for n in result(code,body)['nodes'])
            wait(updated,'normal same-archive publication')
            active.rename(saved);other.rename(active)
            refused(url,token,alpha,beta)
            a.write_text('def must_not_publish_into_other_archive(): pass\n')
            wait(lambda:'sync failed' in log.read_text(),'writer observes identity loss')
            assert contents(active)==before, 'replacement changed while stale process running'
            active.rename(other);saved.rename(active)
            refused(url,token,alpha,beta)
            oldtoken=token
        assert contents(other)==before, 'replacement changed during stale shutdown'
        # Explicit new service configuration while reusing the original archive pathname.
        active.rename(saved);other.rename(active)
        with daemon(bin_,active,b.parent,beta,root) as (url,token,log):
            checked_read(url,token,beta)
            assert read_endpoint(url,oldtoken)[0]==401
            # Also distinguish lease-only replacement from DB replacement and immediate restoration.
            lease=active/'db.writer.lock';held=active/'saved-lease'
            lease.rename(held);lease.touch(mode=0o600)
            refused(url,token,beta)
            lease.unlink();held.rename(lease)
            refused(url,token,beta)
        return {'same_archive_publication':True,'dashboard_and_mcp_refused_replacement':True,
                'unchanged_replacement_files':sorted(before),'writer_refused':True,
                'restoring_old_name_did_not_reauthorize':True,'explicit_new_daemon_served_new_archive':True,
                'new_configured_token_rejected_old_bearer':True,'lease_only_replacement_latched':True}


if __name__=='__main__':
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--binary',type=Path,required=True)
    parsed=ap.parse_args();binary=parsed.binary.resolve();receipt=run(binary)
    receipt.update(binary_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),
                   verifier_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest())
    print(json.dumps(receipt,indent=2))
