"""Actual HTTP/1.1 partial-body admission, explicit queue and authenticated MCP bridge."""
import argparse
import hashlib
import http.client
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

HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent/'mcp_scope'))
from ordered import exchange
SLOTS=8
PAYLOAD=json.dumps({'jsonrpc':'2.0','id':1,'method':'tools/call','params':{'name':'spannercg_explore','arguments':{'query':'queueMarker'}}}).encode()


def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()


class Wire:
    def __init__(self,address,token,origin=False):
        self.sock=socket.create_connection(address,timeout=3)
        self.sock.settimeout(3)
        h=[f'POST /mcp HTTP/1.1',f'Host: {address[0]}:{address[1]}','Content-Type: application/json','Accept: application/json, text/event-stream','Connection: close','Expect: 100-continue',f'Content-Length: {len(PAYLOAD)}']
        if token is not None:h.append('Authorization: Bearer '+token)
        if origin:h.append('Origin: http://127.0.0.1')
        self.sock.sendall(('\r\n'.join(h)+'\r\n\r\n').encode())
    def status(self,timeout=3):
        self.sock.settimeout(timeout);head=b''
        while not head.endswith(b'\r\n\r\n'):
            if len(head)>16384:raise ValueError('oversized fixture response header')
            b=self.sock.recv(1)
            if not b:raise ValueError('unexpected EOF awaiting HTTP status')
            head+=b
        parts=head.decode('iso-8859-1').split('\r\n');status=int(parts[0].split()[1])
        headers={k.lower():v.strip() for line in parts[1:] if ':' in line for k,v in [line.split(':',1)]}
        return status,headers
    def readable(self,t):return bool(select.select([self.sock],[],[],t)[0])
    def finish_query(self):
        self.sock.sendall(PAYLOAD)
        response=http.client.HTTPResponse(self.sock);response.begin()
        assert response.status==200
        raw=response.read(2*1024*1024+1)
        assert len(raw)<=2*1024*1024
        return parsed(json.loads(raw))
    def close(self):self.sock.close()


def parsed(reply):
    assert reply['result']['isError'] is False
    data=json.loads(reply['result']['content'][0]['text'])
    assert data['repo']=='fixture'
    [node]=[n for n in data['nodes'] if n['name']=='queueMarker' and n['filePath']=='marker.ts' and n['kind']=='function']
    assert node['code']['available'] and node['code']['origin']=='indexedSnapshot' and 'return 29' in node['code']['text']
    return data['revision']


def clean_env(home):
    env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_','GOOGLE_','CLOUDSDK_','GIT_'))}
    env.update(HOME=str(home),TMPDIR=str(home),XDG_CACHE_HOME=str(home/'cache'),XDG_CONFIG_HOME=str(home/'config'),GIT_CONFIG_GLOBAL='/dev/null',GIT_CONFIG_NOSYSTEM='1',DO_NOT_TRACK='1')
    env.setdefault('LLVM_PROFILE_FILE',str(home/'profile-%m-%p.profraw'))
    return env


def fill(address,token,all_wires):
    active=[]
    for _ in range(SLOTS):
        w=Wire(address,token);all_wires.append(w)
        # Hyper sends 100 Continue when the application first polls the body.
        assert w.status()[0]==100, 'actual active body admission not witnessed'
        active.append(w)
    return active


def check_reject(address,token,all_wires,expected,origin=False):
    w=Wire(address,token,origin);all_wires.append(w)
    status,headers=w.status()
    assert status==expected,(status,expected)
    if expected==503:assert headers.get('retry-after')=='1'
    w.close()


def scenario(cli,d,db,token,tf,queue_reads,env):
    observed={};wires=[]
    with tempfile.TemporaryFile() as logs:
        args=[cli,'--db',db,'--repo','fixture','http','--listen','127.0.0.1:0','--token-file',tf]
        if queue_reads:args+=['--queue-reads']
        server=subprocess.Popen(args,cwd=d,env=env,stdout=subprocess.DEVNULL,stderr=logs)
        try:
            deadline=time.monotonic()+15;address=None
            while time.monotonic()<deadline and server.poll() is None:
                logs.seek(0);m=re.search(rb'http://127\.0\.0\.1:(\d+)/mcp',logs.read())
                if m:address=('127.0.0.1',int(m[1]));break
                time.sleep(.025)
            assert address is not None
            active=fill(address,token,wires)
            check_reject(address,None,wires,401)
            check_reject(address,token,wires,403,True)
            observed['authorization_before_active']=True
            if not queue_reads:
                check_reject(address,token,wires,503)
                observed['default_ninth_busy_without_body']=True
                for w in active:w.close()
                return observed
            ninth=Wire(address,token);wires.append(ninth)
            assert not ninth.readable(.075), 'pending body polled before permit'
            active.pop().close()
            assert ninth.status(2)[0]==100
            rev=ninth.finish_query();ninth.close()
            observed['ninth_waited_then_real_query']=True
            for w in active:w.close()
            # Refill only when all eight new connections actually witness admission.
            active=fill(address,token,wires)
            start=time.monotonic();pending=[]
            for _ in range(SLOTS+1):
                w=Wire(address,token);wires.append(w);pending.append(w)
            readable=select.select([w.sock for w in pending],[],[],max(.0,.8-(time.monotonic()-start)))[0]
            assert readable, 'ninth pending request did not reject before wait deadline'
            rejected=next(w for w in pending if w.sock==readable[0]);status,h=rejected.status()
            assert status==503 and h.get('retry-after')=='1' and time.monotonic()-start<1
            observed['pending_overcap_before_deadline']=True
            for w in pending:w.close()
            for w in active:w.close()
            active=fill(address,token,wires)
            timeout=Wire(address,token);wires.append(timeout);start=time.monotonic()
            status,h=timeout.status(3)
            assert status==503 and h.get('retry-after')=='1' and time.monotonic()-start>=.9
            timeout.close();observed['queued_deadline_without_body']=True
            for w in active:w.close()
            # Let held partial HTTP bodies disappear; prove a real SDK bridge read.
            frames=[{'id':1,'method':'initialize','params':{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'queue-control','version':'1'}}},{'method':'notifications/initialized','params':{}},{'id':2,'method':'tools/list','params':{}},{'id':3,'method':'tools/call','params':{'name':'spannercg_explore','arguments':{'query':'queueMarker'}}}]
            replies=exchange([cli,'connect','--url',f'http://{address[0]}:{address[1]}/mcp','--token-file',tf,'--queue-reads'],frames,env=env,cwd=d)
            assert {t['name'] for t in replies[1]['result']['tools']}=={'spannercg_explore'}
            assert parsed(replies[2])==rev
            observed['actual_queued_bridge_same_revision_and_grant']=True
            return observed
        finally:
            for w in wires:w.close()
            if server.poll() is None:
                server.send_signal(signal.SIGINT)
                try:assert server.wait(timeout=10)==0
                except subprocess.TimeoutExpired:server.kill();server.wait();raise


def run(cli,prior=None):
    with tempfile.TemporaryDirectory() as work:
        d=Path(work).resolve();env=clean_env(d);src=d/'src';src.mkdir();db=d/'graph.sqlite';tf=d/'token'
        (src/'marker.ts').write_text('export function queueMarker(){return 29;}\n');token=secrets.token_urlsafe(34);tf.write_text(token);tf.chmod(0o600)
        p=subprocess.run([cli,'--db',db,'--repo','fixture','index',src,'--store-source'],cwd=d,env=env,capture_output=True,timeout=60)
        assert p.returncode==0
        observed={'default':scenario(cli,d,db,token,tf,False,env),'queued':scenario(cli,d,db,token,tf,True,env)}
        if prior is not None:
            old_env={**env,'LLVM_PROFILE_FILE':'/dev/null'};old_db=d/'prior.sqlite'
            p=subprocess.run([prior,'--db',old_db,'--repo','fixture','index',src,'--store-source'],cwd=d,env=old_env,capture_output=True,timeout=60)
            assert p.returncode==0
            observed['prior_default']=scenario(prior,d,old_db,token,tf,False,old_env)
            assert observed['prior_default']==observed['default']
        return observed


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);p.add_argument('--prior',type=Path);a=p.parse_args();cli=a.binary.resolve();prior=a.prior.resolve() if a.prior else None;before=digest(cli);old=digest(prior) if prior else None;observed=run(cli,prior);assert before==digest(cli) and (prior is None or old==digest(prior))
    a.out.write_text(json.dumps({'binary_sha256':before,'prior_binary_sha256':old,'runner_sha256':digest(Path(__file__)),'ordered_helper_sha256':digest(HERE.parent/'mcp_scope/ordered.py'),'observed':observed,'scope':'Live local HTTP/1.1 100-continue as body-poll witness, explicit wait cap and actual authenticated SDK bridge. No bearer/body/local paths/telemetry retained.'},indent=2)+'\n');print(observed)
