#!/usr/bin/env python3
"""Real compiled CLI, stdio process, stateless HTTP, transport bridge and concurrent revisions."""
import argparse,concurrent.futures as cf,json,os,re,secrets,select,subprocess,tempfile,urllib.error,urllib.request
from pathlib import Path
P=argparse.ArgumentParser(description=__doc__);P.add_argument('binary',type=Path);a=P.parse_args();b=a.binary.resolve()
def request(method,i=None,params=None):
    v={'jsonrpc':'2.0','method':method}
    if i is not None:v['id']=i
    if params is not None:v['params']=params
    return v
init=request('initialize',1,dict(protocolVersion='2025-11-25',capabilities={},clientInfo=dict(name='independent-qa',version='1')))
ready=request('notifications/initialized')
tools=request('tools/list',2)
def use(name,args):return request('tools/call',3,dict(name='spannercg_'+name,arguments=args))
def session(command,frames):
    # Real SDKs require negotiation before calls and may stop pending work on EOF.
    with subprocess.Popen(command,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,bufsize=0) as proc:
        replies=[]
        try:
            for frame in frames:
                proc.stdin.write((json.dumps(frame)+'\n').encode());proc.stdin.flush()
                if 'id' not in frame:continue
                if not select.select([proc.stdout],[],[],20)[0]:raise TimeoutError(frame['method'])
                response=json.loads(proc.stdout.readline())
                assert response['id']==frame['id'],response
                replies.append(response)
        finally:
            proc.stdin.close()
            try:proc.wait(3)
            except subprocess.TimeoutExpired:proc.terminate()
        return replies
def content(r):
    assert not r['result'].get('isError',False),r
    return json.loads(r['result']['content'][0]['text'])
def run(w):
    src=w/'source';src.mkdir();db=w/'graph.db';token=w/'token';secret=secrets.token_urlsafe(36)
    token.write_text(secret);token.chmod(0o600)
    prefix=[b,'--db',db,'--repo','billing']
    def cmd(*args):return json.loads(subprocess.check_output([*prefix,*args],text=True,timeout=30))
    def publication(marker):
        (src/'billing.py').write_text(f'def invoice_{marker}():\n    return "{marker}"\n')
        (src/'test_billing.py').write_text(f'from billing import invoice_{marker}\n\ndef test_bill():\n    return invoice_{marker}()\n')
        return cmd('sync',src,'--store-source')['revision']
    rev_a=publication("ALPHA");rev_b=publication("BETA");publication("ALPHA")
    revs={rev_a:"ALPHA",rev_b:"BETA"}
    q=use('explore',{'query':'invoice','maxFiles':4})
    def verify(r):
        ans=content(r);marker=revs[ans['revision']]
        assert ans['revisions']=={'billing':ans['revision']},ans
        matched=[x for x in ans['nodes'] if x['name'].startswith('invoice_')]
        assert matched and all(n['name']=='invoice_'+marker and n['code']['available'] and f'return "{marker}"' in n['code']['text'] for n in matched),ans
        return marker
    frames=[init,ready,tools,q]
    local=session([*prefix,'serve'],frames)
    assert [t['name'] for t in local[1]['result']['tools']]==['spannercg_explore'],local[1]
    assert verify(local[2])=='ALPHA'
    affected=cmd('affected','billing.py')
    assert affected['affectedTests']==['test_billing.py'],affected
    server=subprocess.Popen([*prefix,'http','--listen','127.0.0.1:0','--token-file',token],stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,text=True)
    try:
        log=server.stderr.readline();url=re.search(r'http://127\.0\.0\.1:[0-9]+/mcp',log)
        assert url,log
        url=url.group(0)
        opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
        def rpc(frame,auth=True):
            headers={'Accept':'application/json, text/event-stream','Content-Type':'application/json','MCP-Protocol-Version':'2025-11-25'}
            if auth:headers['Authorization']='Bearer '+secret
            req=urllib.request.Request(url,method='POST',data=json.dumps(frame).encode(),headers=headers)
            with opener.open(req,timeout=15) as result:
                data=result.read();return result.status,json.loads(data) if data else None
        try:rpc(q,False)
        except urllib.error.HTTPError as ex:assert ex.code==401
        else:raise AssertionError('missing credentials accepted')
        assert rpc(ready)[0]==202
        hidden=rpc(use('status',{}))[1]
        assert hidden['error']['code']==-32602,hidden
        bridge=session([b,'connect','--url',url,'--token-file',token],frames)
        assert verify(bridge[2])=='ALPHA'
        # Source from snapshot (even on HTTP: no shared checkout is assumed).
        moved=w/'moved';src.rename(moved)
        assert verify(rpc(q)[1])=='ALPHA'
        moved.rename(src)
        def read(n):return [verify(rpc(q)[1]) for _ in range(n)]
        def publish():
            for n in range(24):publication('BETA' if n%2==0 else 'ALPHA')
        with cf.ThreadPoolExecutor(max_workers=5) as pool:
            p=pool.submit(publish);readers=[pool.submit(read,24) for _ in range(4)]
            statuses=sum((f.result() for f in readers),[]);p.result()
        assert set(statuses)=={'ALPHA','BETA'},statuses
        (src/'test_billing.py').unlink()
        cmd('sync',src,'--store-source')
        assert cmd('affected','billing.py')['affectedTests']==[], 'deleted test remained in the graph'
        return {'stdio_lifecycle_and_advertised_tool':True,'unauthenticated_http_status':401,'unlisted_tool_rejected':True,'http_notification_status':202,'actual_stdio_to_http_bridge':True,'read_snapshot_without_checkout':True,'related_test_found_and_disappears_after_delete_sync':True,'concurrent_writes':24,'concurrent_http_reads':len(statuses),'both_revisions_observed':True,'mixed_revision_source_or_symbol_reads':0}
    finally:
        server.terminate()
        try:server.wait(5)
        except subprocess.TimeoutExpired:server.kill();server.wait()
with tempfile.TemporaryDirectory() as work:print(json.dumps(run(Path(work)),indent=2))
