"""Differential user CLI and negotiated rmcp reads over 3,000 real definitions, never a mocked backend."""
import argparse,hashlib,json,os,selectors,sqlite3,subprocess,tempfile
from pathlib import Path

def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def run(cli):
    identity=sha(cli);checks=[];sizes={}
    def check(label,condition):
        if not condition:raise AssertionError(label)
        checks.append(label)
    with tempfile.TemporaryDirectory() as work:
        w=Path(work);pr=w/'repo';pr.mkdir();other=w/'other';other.mkdir();db=w/'graph.sqlite'
        fixture=hashlib.sha256()
        for file in range(60):
            src=''.join(f'def fixture_symbol_{i:04d}():\n    return {i}\n' for i in range(file*50,file*50+50))
            path=f'part{file:02d}.py';(pr/path).write_text(src);fixture.update(path.encode()+b'\0'+src.encode())
        sentinel='only_other_scope_fixture'
        (other/'scope.py').write_text('def '+sentinel+'(): pass\n')
        env=dict(PATH=os.defpath,HOME=str(w),XDG_CONFIG_HOME=str(w/'xdg'),LC_ALL='C')
        if os.environ.get('LLVM_PROFILE_FILE'):env['LLVM_PROFILE_FILE']=os.environ['LLVM_PROFILE_FILE']
        def command(repo,*args):
            return json.loads(subprocess.check_output([cli,'--db',db,'--repo',repo,*args],cwd=w,env=env,stderr=subprocess.PIPE,timeout=140))
        command('large','index',pr);command('other','index',other)
        with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as conn:
            n=conn.execute("select count(distinct name) from node where repo='large' and kind='function' and name glob 'fixture_symbol_[0-9][0-9][0-9][0-9]'").fetchone()[0]
        check('3000 distinct persisted fixture definitions',n==3000)
        cmd=[cli,'--db',db,'--repo','large','serve','--mcp']
        # A misspelled configured grant must not silently enable a read tool.
        bad=subprocess.run([*cmd,'--tools','spannercg_spannercg_search'],input=(json.dumps({'jsonrpc':'2.0','id':1,'method':'initialize','params':{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'bad-config','version':'1'}}})+'\n').encode(),env=env,cwd=w,capture_output=True,timeout=10)
        check('malformed configured tool fails at startup',bad.returncode!=0 and not bad.stdout and b'unknown tool spannercg_spannercg_search' in bad.stderr)
        with subprocess.Popen([*cmd,'--tools',' search,node '],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env,cwd=w,bufsize=0) as p:
            with selectors.DefaultSelector() as selector:
                selector.register(p.stdout,selectors.EVENT_READ);counter=0
                def rpc(method,params,notify=False):
                    nonlocal counter
                    msg=dict(jsonrpc='2.0',method=method,params=params)
                    if not notify:counter+=1;msg['id']=counter
                    p.stdin.write(json.dumps(msg).encode()+b'\n');p.stdin.flush()
                    if notify:return None
                    if not selector.select(15):raise TimeoutError(method)
                    line=p.stdout.readline(2_097_154)
                    if not line.endswith(b'\n'):raise AssertionError('missing or oversized wire reply')
                    frame=json.loads(line)
                    if frame.get('id')!=counter:raise AssertionError('wrong MCP id')
                    return frame
                proto='2025-11-25'
                hello=rpc('initialize',dict(protocolVersion=proto,capabilities={},clientInfo=dict(name='large-fixture',version='1')))
                check('protocol negotiated',hello['result']['protocolVersion']==proto)
                rpc('notifications/initialized',{},True)
                tools=rpc('tools/list',{})['result']['tools']
                check('configured subset exactly node and search',{t['name'] for t in tools}=={'spannercg_node','spannercg_search'})
                annotations={'readOnlyHint':True,'destructiveHint':False,'idempotentHint':True,'openWorldHint':False}
                check('both listed tools annotate four policies',all(all(t['annotations'].get(k) is v for k,v in annotations.items()) for t in tools))
                def call(name,**args):return rpc('tools/call',dict(name='spannercg_'+name,arguments=args))
                def ok(**args):
                    result=call('search',**args)['result']
                    if result.get('isError'):raise AssertionError('unexpected search refusal')
                    return json.loads(result['content'][0]['text'])
                for label,name,args in [('null query','search',{'query':None}),('empty query','search',{'query':''}),('excessive limit','search',{'query':'fixture_symbol','limit':999999}),('negative limit','search',{'query':'fixture_symbol','limit':-5}),('string limit','search',{'query':'fixture_symbol','limit':'abc'}),('unknown tool not enabled','status',{}),('missing symbol/file','node',{}),('object query','search',{'query':{}})]:
                    result=call(name,**args)
                    check(label+' refused through JSON-RPC invalid params',result.get('error',{}).get('code')==-32602 and 'result' not in result)
                out=call('search',query=sentinel,projectPath=str(other))
                check('no client-supplied path switches checkout',out.get('result',{}).get('isError') is True and sentinel not in json.dumps(out))
                check('default repository does not return the sibling marker',all(r['name']!=sentinel for r in ok(query=sentinel)['nodes']))
                sibling=ok(query=sentinel,repo='other')
                check('explicit repo switch selects a published sibling in the same DB trust domain',sibling['repo']=='other' and [r['name'] for r in sibling['nodes'] if r['kind']=='function']==[sentinel])
                for limit in [1,100]:
                    args=dict(query='fixture_symbol',limit=limit)
                    a=command('large','query',args['query'],'--limit',str(limit));b=ok(**args)
                    check(f'CLI equals MCP at {limit}',a==b)
                    check(f'result bound and honest truncation at {limit}',len(b['nodes'])==limit and b['truncated'] is True and b['repo']=='large')
                    check(f'only unique matching function nodes at {limit}',all(x['kind']=='function' and x['name'].startswith('fixture_symbol_') for x in b['nodes']) and len({x['id'] for x in b['nodes']})==limit)
                    sizes[str(limit)]=len(json.dumps(b,ensure_ascii=False,separators=(',',':')).encode())
                check('exact last indexed function is reachable',ok(query='fixture_symbol_2999')['nodes'][0]['name']=='fixture_symbol_2999')
                p.stdin.close();check('clean stdio shutdown',p.wait(timeout=10)==0)
                check('other-repo marker not logged',sentinel.encode() not in p.stderr.read())
    check('same executable after probe',identity==sha(cli))
    return dict(binary_sha256=identity,runner_sha256=sha(__file__),fixture_sha256=fixture.hexdigest(),persisted_definitions=n,
                normalized_result_bytes=sizes,checks=checks,scope='Actual persisted synthetic Python project, real CLI+stdio. A default repo is not an ACL; same physical database is one trust domain; normalized JSON byte counts are not token statistics or a measurement of protocol maximum.')
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    d=run(a.binary.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n');print(len(d['checks']),d['persisted_definitions'])
