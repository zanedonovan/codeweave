"""Actual local daemon observation/atomic publication, no exposed fault seam.

Native injected backend errors and real descriptor exhaustion are qualified by
separate named Rust tests. This driver uses only public CLI/official MCP bridge.
"""
import argparse,hashlib,json,os,re,sqlite3,subprocess,sys,tempfile,time
from contextlib import closing
from pathlib import Path
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent/'mcp_scope'))
from ordered import exchange

def sha(p):
    with Path(p).open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()

def poll(callback,accept,why,seconds=15):
    deadline=time.monotonic()+seconds
    while time.monotonic()<deadline:
        v=callback()
        if accept(v):return v
        time.sleep(.035)
    raise AssertionError(why)

def measure(cli):
    cli=cli.resolve();digest=sha(cli);checks={}
    def checked(name,ok):assert name not in checks and ok,name;checks[name]=True
    with tempfile.TemporaryDirectory(prefix='cw30-watch-public-')as tmp:
        t=Path(tmp).resolve();home=t/'home';home.mkdir();root=t/'checkout';root.mkdir();peer=t/'peer';peer.mkdir();ctrl=t/'control';ctrl.mkdir(mode=0o700)
        env={k:v for k,v in os.environ.items()if not k.startswith(('GIT_','SPANNERCG_','CODEWEAVE_','GOOGLE_','CLOUDSDK_'))};env.update(HOME=str(home),XDG_CONFIG_HOME=str(home/'cfg'),XDG_CACHE_HOME=str(home/'cache'))
        token=t/'token';token.write_text('fixture-local-watch-receipt-token-012345678901234567890123456789');token.chmod(0o600)
        db=t/'graph';source=root/'tracked.ts';source.write_text('export function entrySymbol(){return 1}\n');(peer/'sibling.ts').write_text('export function siblingSymbol(){return 1}\n')
        base=[cli,'--db',db,'--json'];log=t/'daemon.log'
        def args(repo,*params):return [*base,'--repo',repo,*map(str,params)]
        def call(repo,*params):return json.loads(subprocess.check_output(args(repo,*params),cwd=t,env=env,stderr=subprocess.PIPE,timeout=20))
        def connect(readonly=False):return sqlite3.connect(db.as_uri()+'?mode='+('ro'if readonly else'rw'),uri=True,isolation_level=None,timeout=.5)
        def rows(c):return {k:c.execute(sql).fetchall()for k,sql in {'repo':'select id,revision,indexed_at from repo order by id','file':'select repo,path,language,data,source from file order by repo,path','node':'select repo,id,data from node order by repo,id','edge':'select repo,src,dst,kind,line,col,provenance from edge order by repo,src,dst,kind,line,col,provenance','provenance':'select repo,data from provenance order by repo','evidence':'select repo,data from derivation_evidence order by repo','scan':'select repo,revision,data from publication_scan order by repo'}.items()}
        def fresh_rows():
            with closing(connect(True))as c:return rows(c)
        call('r','index',root);call('peer','index',peer)
        with log.open('wb')as err:
            child=subprocess.Popen(args('r','daemon',root,'--listen','127.0.0.1:0','--token-file',token,'--control-dir',ctrl,'--debounce-ms','150','--reconcile-secs','3600'),cwd=t,env=env,stdout=subprocess.DEVNULL,stderr=err)
        try:
            opened=poll(lambda:log.read_text(),lambda s:'watch ready' in s and re.search(r'http://127\.0\.0\.1:\d+/mcp',s),'actual daemon not ready',25)
            url=re.search(r'http://127\.0\.0\.1:\d+/mcp',opened)[0];remote=[cli,'connect','--url',url,'--token-file',token]
            def read(query='entrySymbol',repo='r',command=remote):
                frames=[{'id':1,'method':'initialize','params':{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'watch-health30','version':'1'}}},{'method':'notifications/initialized','params':{}},{'id':2,'method':'tools/list','params':{}},{'id':3,'method':'tools/call','params':{'name':'spannercg_explore','arguments':{'repo':repo,'query':query}}}]
                init,catalog,reply=exchange(command,frames,env=env,cwd=t)
                assert init['result']['protocolVersion']=='2025-11-25'
                assert [r['name']for r in catalog['result']['tools']]==['spannercg_explore']
                result=reply['result'];assert not result.get('isError');meta=result.get('_meta',{}).get('codeweave/watch')
                if meta is not None:
                    assert set(meta)=={'namedPending','fullReconcilePending','publicationRunning','retryPending','degraded','subscriptionState','subscriptionRetryPending','observationIsNotFreshnessProof','sample'}
                    assert meta['subscriptionState']in('untracked','starting','recovering','polling','reconciling','subscribed') and type(meta['subscriptionRetryPending'])is bool
                    assert len(json.dumps(meta,ensure_ascii=False).encode())<=512 and meta['observationIsNotFreshnessProof'] and 'tracked.ts' not in json.dumps(meta) and str(t)not in json.dumps(meta) and token.read_text()not in json.dumps(meta)
                return json.loads(result['content'][0]['text']),meta
            start=poll(read,lambda v:v[1]and v[1]['subscriptionState']=='subscribed' and not v[1]['publicationRunning'] and not v[1]['fullReconcilePending'],'subscription not reconciled')
            checked('real_daemon_subscribed_after_fenced_full',start[1]['subscriptionRetryPending'] is False and start[1]['degraded'] is False)
            checked('unrelated_repo_and_ordinary_stdio_do_not_receive_watched_receipt',read('siblingSymbol','peer')[1]is None and read(command=[cli,'--db',db,'--repo','r','serve','--mcp'])[1]is None)
            before=fresh_rows();revision=start[0]['revision'];peer_revision=call('peer','status')['revision']
            with closing(connect(True))as pinned,closing(connect())as writer:
                pinned.execute('BEGIN');assert rows(pinned)==before
                writer.execute("CREATE TRIGGER reject_watch_health BEFORE INSERT ON provenance WHEN NEW.repo='r' BEGIN SELECT RAISE(ABORT,'controlled watch health publication fault'); END")
                source.write_text('export function repairedSymbol(){return 2}\n')
                fault=poll(lambda:read('repairedSymbol'),lambda v:v[1]and v[1]['retryPending'] and 'controlled watch health publication fault' in log.read_text(),'actual SQLite publication fault not observed')
                checked('publication_error_does_not_invent_backend_fault',fault[0]['revision']==revision and fault[1]['subscriptionState']=='subscribed' and fault[1]['subscriptionRetryPending']is False and not any(n['name']=='repairedSymbol'for n in fault[0]['nodes']))
                checked('failed_publication_preserves_pinned_and_fresh_graphs',rows(pinned)==before and fresh_rows()==before)
                writer.execute('DROP TRIGGER reject_watch_health')
                fixed=poll(lambda:read('repairedSymbol'),lambda v:v[0]['revision']!=revision and v[1]and not v[1]['retryPending'] and not v[1]['publicationRunning'] and any(n['name']=='repairedSymbol'for n in v[0]['nodes']),'retained queued signal did not repair without further edit')
                checked('real_queued_repair_and_subscription_remain_distinct',fixed[1]['subscriptionState']=='subscribed' and fixed[1]['subscriptionRetryPending'] is False and not fixed[1]['degraded'] and rows(pinned)==before and call('peer','status')['revision']==peer_revision)
                independent=t/'fresh-graph';new=json.loads(subprocess.check_output([cli,'--db',independent,'--repo','r','--json','index',root],cwd=t,env=env,stderr=subprocess.PIPE,timeout=20))
                checked('repaired_graph_agrees_with_independent_full_index',new['revision']==fixed[0]['revision'])
            run=call('r','daemon-status','--control-dir',ctrl);assert run['state']=='ready' and run['verifiedGeneration']
            stopped=call('r','daemon-stop','--control-dir',ctrl,'--run-id',run['runId'],'--yes','--wait-secs',10)
            checked('actual_owner_stop_after_watch_activity',stopped['confirmed'] and child.wait(timeout=10)==0 and call('r','writer-status')['writerActive'] is False)
        finally:
            if child.poll() is None:child.kill()
            child.wait(timeout=10)
    assert sha(cli)==digest
    return {'binary_sha256':digest,'driver_sha256':sha(Path(__file__)),'transport_sha256':sha(HERE.parent/'mcp_scope/ordered.py'),'observations':checks,'scope':'Live native watcher, local owner daemon and official authenticated rmcp bridge; separate actual SQLite publication failure and retained retry, no production fault injection endpoint or freshness claim.'}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--cli',required=True,type=Path);p.add_argument('--out',required=True,type=Path);a=p.parse_args();d=measure(a.cli);a.out.write_text(json.dumps(d,indent=2)+'\n');print(f"{len(d['observations'])} real public watcher checks passed")
