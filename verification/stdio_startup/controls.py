"""Actual startup, local query and authenticated bridge controls with isolated fixtures."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import select
import signal
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent/'mcp_scope'))
from ordered import exchange
TIMEOUT='SPANNERCG_STARTUP_HANDSHAKE_TIMEOUT_MS'


def digest(path):return hashlib.sha256(path.read_bytes()).hexdigest()


def legacy_frames():
    return [{'id':1,'method':'initialize','params':{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'startup-check','version':'1'}}},{'method':'notifications/initialized','params':{}},{'id':2,'method':'tools/list','params':{}},{'id':3,'method':'tools/call','params':{'name':'spannercg_explore','arguments':{'query':'startupMarker'}}}]


def modern_frames():
    meta={'io.modelcontextprotocol/protocolVersion':'2026-07-28','io.modelcontextprotocol/clientInfo':{'name':'startup-check','version':'1'},'io.modelcontextprotocol/clientCapabilities':{}}
    return [{'id':1,'method':'server/discover','params':{'_meta':meta}},{'id':2,'method':'tools/list','params':{'_meta':meta}},{'id':3,'method':'tools/call','params':{'_meta':meta,'name':'spannercg_explore','arguments':{'query':'startupMarker'}}}]


def result(replies):
    assert {x['name'] for x in replies[1]['result']['tools']}=={'spannercg_explore'}
    assert not replies[2]['result']['isError']
    raw=json.loads(replies[2]['result']['content'][0]['text'])
    assert raw['repo']=='fixture'
    [node]=[n for n in raw['nodes'] if n['name']=='startupMarker' and n['filePath']=='marker.ts' and n['kind']=='function']
    assert node['code']['available'] and node['code']['origin']=='indexedSnapshot' and 'return 7' in node['code']['text']
    return raw


def clean_env(home):
    env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_','GOOGLE_','CLOUDSDK_','GIT_'))}
    env.update(HOME=str(home),XDG_CACHE_HOME=str(home/'cache'),XDG_CONFIG_HOME=str(home/'config'),TMPDIR=str(home),GIT_CONFIG_GLOBAL='/dev/null',GIT_CONFIG_NOSYSTEM='1',DO_NOT_TRACK='1')
    env.setdefault('LLVM_PROFILE_FILE',str(home/'profile-%m-%p.profraw'))
    return env


def stop(p):
    if p.poll() is None:p.kill()
    p.wait(timeout=5)
    for stream in (p.stdin,p.stdout,p.stderr):
        if stream is not None:stream.close()


def held_idle(args,env,cwd):
    t=time.monotonic();p=subprocess.Popen(args,cwd=cwd,env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    try:
        code=p.wait(timeout=5)
        out=p.stdout.read();err=p.stderr.read()
        return code,out,err,time.monotonic()-t
    finally:stop(p)


def prior_idle(cli,root,env):
    p=subprocess.Popen([cli,'--db',root/'old-absent.sqlite','serve'],cwd=root,env={**env,TIMEOUT:'200','LLVM_PROFILE_FILE':'/dev/null'},stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    try:
        try:p.wait(timeout=1.5)
        except subprocess.TimeoutExpired:alive=True
        else:alive=False
        assert alive, 'prior subject unexpectedly has initial idle backstop'
        p.stdin.close();code=p.wait(timeout=6)
        return {'alive_after_configured_timeout':alive,'eof_exit_code':code}
    finally:stop(p)


def run(cli,prior):
    checks={}
    with tempfile.TemporaryDirectory() as work:
        t=Path(work).resolve();env=clean_env(t);db=t/'graph.sqlite';src=t/'src';src.mkdir()
        (src/'marker.ts').write_text('export function startupMarker(){return 7;}\n')
        absent=t/'absent.sqlite'
        args=[cli,'--db',absent,'serve']
        a,b,c,elapsed=held_idle(args,{**env,TIMEOUT:'200'},t)
        assert a==0 and not b and b'No MCP traffic since startup' in c and elapsed>=0.2 and not absent.exists()
        checks['actual_idle_fifo_clean_exit_no_archive']=True
        for invalid in ('','-1','1e3','86400001','x'):
            a,b,c,_=held_idle(args,{**env,TIMEOUT:invalid},t)
            assert a!=0 and not b and b'stdio startup timeout' in c and not absent.exists()
        checks['strict_invalid_values_actual']=True
        if prior is not None:checks['prior_idle']=prior_idle(prior,t,env)
        # The regular-file input is deliberately ineligible, so invalid timeout is ignored.
        regular=t/'requests'
        regular.write_text(json.dumps({'jsonrpc':'2.0',**legacy_frames()[0]})+'\n')
        with regular.open('rb') as f:
            plain=subprocess.run(args,cwd=t,env={**env,TIMEOUT:'invalid'},stdin=f,capture_output=True,timeout=8)
        assert plain.returncode==0 and b'stdio startup timeout' not in plain.stderr
        [init]=[json.loads(line) for line in plain.stdout.splitlines()]
        assert init['id']==1 and init['result']['protocolVersion']=='2025-11-25'
        checks['regular_file_existing_sdk_path']=True
        # Setup/index + HTTP listener do not consult the stdio startup setting.
        index=subprocess.run([cli,'--db',db,'--repo','fixture','index',src,'--store-source'],cwd=t,env={**env,TIMEOUT:'invalid'},capture_output=True,timeout=60)
        assert index.returncode==0
        local=result(exchange([cli,'--db',db,'--repo','fixture','serve'],legacy_frames(),env={**env,TIMEOUT:'200'},cwd=t))
        checks['actual_local_sdk_default_read']=True
        modern=exchange([cli,'--db',db,'--repo','fixture','serve'],modern_frames(),env={**env,TIMEOUT:'200'},cwd=t)
        assert '2026-07-28' in modern[0]['result']['supportedVersions'] and result(modern)['revision']==local['revision']
        checks['actual_modern_sdk_discover_and_read']=True
        token=secrets.token_urlsafe(34);tf=t/'token';tf.write_text(token);tf.chmod(0o600)
        with socket.socket() as listener:
            listener.bind(('127.0.0.1',0));listener.listen(1)
            url=f'http://127.0.0.1:{listener.getsockname()[1]}/mcp'
            args2=[cli,'connect','--url',url,'--token-file',tf]
            a,b,c,_=held_idle(args2,{**env,TIMEOUT:'200'},t)
            assert a==0 and not b and b'No MCP traffic since startup' in c and not select.select([listener],[],[],0)[0]
            checks['actual_abandoned_bridge_no_connection']=True
            if prior is not None:
                p=subprocess.Popen([prior,*args2[1:]],cwd=t,env={**env,TIMEOUT:'200','LLVM_PROFILE_FILE':'/dev/null'},stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
                try:
                    assert select.select([listener],[],[],6)[0], 'prior bridge did not connect'
                    peer,_=listener.accept()
                    with peer:
                        peer.settimeout(4)
                        # Discard request bytes; only verify the method prefix.
                        prefix=b''
                        while len(prefix)<5:
                            block=peer.recv(5-len(prefix))
                            if not block:break
                            prefix+=block
                        assert prefix==b'POST '
                    checks['prior_bridge_contacted_remote_before_input']=True
                finally:stop(p)
        with tempfile.TemporaryFile() as logs:
            server=subprocess.Popen([cli,'--db',db,'--repo','fixture','http','--listen','127.0.0.1:0','--token-file',tf],cwd=t,env={**env,TIMEOUT:'invalid'},stdout=subprocess.DEVNULL,stderr=logs)
            try:
                deadline=time.monotonic()+12;url=None
                while time.monotonic()<deadline and server.poll() is None:
                    logs.seek(0);m=re.search(rb'http://127\.0\.0\.1:[0-9]+/mcp',logs.read())
                    if m:url=m[0].decode();break
                    time.sleep(.025)
                assert url is not None, 'actual HTTP listener not ready'
                request=urllib.request.Request(url,method='POST',data=b'{}',headers={'Content-Type':'application/json','Accept':'application/json, text/event-stream'})
                try:urllib.request.build_opener(urllib.request.ProxyHandler({})).open(request,timeout=4)
                except urllib.error.HTTPError as error:assert error.code==401
                else:raise AssertionError('unauthenticated HTTP request accepted')
                bridge=result(exchange([cli,'connect','--url',url,'--token-file',tf],legacy_frames(),env={**env,TIMEOUT:'200'},cwd=t))
                assert bridge['repo']==local['repo'] and bridge['revision']==local['revision']
                checks['actual_bearer_http_and_bridge_same_revision']=True
                modern_bridge=exchange([cli,'connect','--url',url,'--token-file',tf],modern_frames(),env={**env,TIMEOUT:'200'},cwd=t)
                assert '2026-07-28' in modern_bridge[0]['result']['supportedVersions'] and result(modern_bridge)['revision']==local['revision']
                checks['actual_modern_bridge_same_revision']=True
            finally:
                server.send_signal(signal.SIGINT)
                try:assert server.wait(timeout=6)==0
                except subprocess.TimeoutExpired:server.kill();server.wait();raise
        assert not absent.exists()
    return checks


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);p.add_argument('--prior',type=Path);a=p.parse_args()
    cli=a.binary.resolve();prior=a.prior.resolve() if a.prior else None;before=digest(cli);old=digest(prior) if prior else None
    observed=run(cli,prior)
    assert before==digest(cli) and (prior is None or old==digest(prior))
    a.out.write_text(json.dumps({'binary_sha256':before,'prior_binary_sha256':old,'runner_sha256':digest(Path(__file__)),'ordered_helper_sha256':digest(HERE.parent/'mcp_scope/ordered.py'),'observed':observed,'scope':'Live local stdio, real loopback transport and authenticated SDK bridge. No request, credential, local path, or environment telemetry retained.'},indent=2)+'\n');print(observed)
