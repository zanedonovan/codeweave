"""Observe the exact prior CLI on a disposable actual native watch/daemon.

The inaccessible ignored child is an actual filesystem permission control, not
proof of which internal backend callback was emitted. We never exhaust a shared
watch quota or infer a backend fault from a bare rescan indication.
"""
import argparse,hashlib,json,os,re,signal,subprocess,sys,tempfile,time
from pathlib import Path
HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[1]
sys.path.insert(0,str(HERE.parent/'mcp_scope'))
from ordered import exchange
PIN='e2cf557dcf2d0150566a8be2619dbb8f55f529e0'
PRIOR='17152420f5740820dbda04a5d4f0cfa132fb8e79369279474f15b90084158a0a'
def sha(p):
    with Path(p).open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def poll(f,p,why,seconds=15):
    deadline=time.monotonic()+seconds
    while time.monotonic()<deadline:
        v=f()
        if p(v):return v
        time.sleep(.035)
    raise AssertionError(why)
def measure(cli):
    cli=cli.resolve();assert sha(cli)==PRIOR
    sources={p:hashlib.sha256(subprocess.check_output(['git','show',PIN+':'+p],cwd=ROOT)).hexdigest()for p in ('crates/cli/src/lifecycle/watch.rs','crates/cli/src/watch_queue.rs','crates/cli/src/watch_scope.rs')}
    env={k:v for k,v in os.environ.items()if not k.startswith(('GIT_','SPANNERCG_','CODEWEAVE_','GOOGLE_','CLOUDSDK_'))};env['LLVM_PROFILE_FILE']=os.devnull
    with tempfile.TemporaryDirectory(prefix='cw30-existing-watch-')as tmp:
        t=Path(tmp).resolve();home=t/'home';home.mkdir();env.update(HOME=str(home),XDG_CONFIG_HOME=str(home/'cfg'),XDG_CACHE_HOME=str(home/'cache'))
        root=t/'checkout';root.mkdir();ignored=root/'target';ignored.mkdir();src=root/'entry.ts';src.write_text('export function entrySymbol(){return 1}\n')
        db=t/'graph';token=t/'token';token.write_text('fixture-local-watch-token-012345678901234567890123456789');token.chmod(0o600);control=t/'control';control.mkdir(mode=0o700)
        base=[cli,'--db',db,'--repo','r','--json'];log=t/'daemon.log'
        def call(*args):return json.loads(subprocess.check_output([*base,*map(str,args)],cwd=t,env=env,stderr=subprocess.PIPE,timeout=20))
        with log.open('wb')as err:
            child=subprocess.Popen([*base,'daemon',root,'--listen','127.0.0.1:0','--token-file',token,'--control-dir',control,'--debounce-ms','2000','--reconcile-secs','3600'],cwd=t,env=env,stdout=subprocess.DEVNULL,stderr=err)
        blocked=ignored/'inaccessible';denied=False;hint=False
        try:
            opened=poll(lambda:log.read_text(),lambda s: 'watch ready' in s and re.search(r'http://127\.0\.0\.1:\d+/mcp',s),'old actual daemon did not become ready',25)
            url=re.search(r'http://127\.0\.0\.1:\d+/mcp',opened)[0]
            def read(query='entrySymbol'):
                frames=[{'id':1,'method':'initialize','params':{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'baseline','version':'1'}}},{'method':'notifications/initialized','params':{}},{'id':2,'method':'tools/call','params':{'name':'spannercg_explore','arguments':{'repo':'r','query':query}}}]
                init,reply=exchange([cli,'connect','--url',url,'--token-file',token],frames,env=env,cwd=t)
                assert init['result']['protocolVersion']=='2025-11-25'
                data=reply['result'];assert not data.get('isError');r=data['_meta']['codeweave/watch'];assert r['observationIsNotFreshnessProof'] and 'subscriptionState' not in r and 'subscriptionRetryPending' not in r
                return json.loads(data['content'][0]['text']),r
            initial=poll(read,lambda x: not x[1]['fullReconcilePending'] and not x[1]['publicationRunning'] and x[1]['namedPending']==0,'old receipt never settled')
            previous=initial[0]['revision'];assert not initial[1]['degraded']
            blocked.mkdir(mode=0)
            # Genuine inaccessible child, but do not infer notify callback kind.
            try:list(blocked.iterdir())
            except PermissionError:denied=True
            deadline=time.monotonic()+1.8
            while time.monotonic()<deadline:
                got=read();hint=hint or got[1]['fullReconcilePending'] or got[1]['publicationRunning']
                assert got[0]['revision']==previous
                time.sleep(.05)
            # Old code can observe only queue state; even after an actual
            # permission-rescan hint, there is no independent coverage state.
            settled=poll(read,lambda x: not x[1]['fullReconcilePending'] and not x[1]['publicationRunning'],'old ignored-subtree reconciliation unsettled')
            assert not settled[1]['degraded'] and settled[0]['revision']==previous
            blocked.chmod(0o700);blocked.rmdir()
            src.write_text('export function freshSymbol(){return 2}\n')
            new=poll(lambda:read('freshSymbol'),lambda x:x[0]['revision']!=previous and any(n['name']=='freshSymbol'for n in x[0]['nodes']),'old real OS notification not published',20)
            assert new[1]['observationIsNotFreshnessProof'] and call('status')['revision']==new[0]['revision']
            run=call('daemon-status','--control-dir',control)['runId']
            assert call('daemon-stop','--control-dir',control,'--run-id',run,'--yes','--wait-secs',10)['confirmed']
            assert child.wait(timeout=10)==0
        finally:
            if blocked.exists():blocked.chmod(0o700)
            if child.poll() is None:child.kill()
            child.wait(timeout=10)
    assert sha(cli)==PRIOR
    return {'product':PIN,'binary_sha256':PRIOR,'driver_sha256':sha(Path(__file__)),'transport_sha256':sha(HERE.parent/'mcp_scope/ordered.py'),'source_sha256':sources,'actual_old_subscription_metadata_absent':True,'actual_old_receipt_keys':sorted(initial[1]),'real_permission_denial_in_ignored_child':denied,'rescan_hint_observed_after_actual_child_creation':hint,'actual_old_receipt_settled_without_subscription_health_field':True,'actual_later_os_edit_published':True,'actual_owner_stop_confirmed':True,'scope':'Live prior daemon and actual filesystem permission/notification controls; rescan hint alone does not identify a backend callback error.'}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--cli',required=True,type=Path);p.add_argument('--out',required=True,type=Path);a=p.parse_args();d=measure(a.cli);a.out.write_text(json.dumps(d,indent=2)+'\n');print({k:v for k,v in d.items()if isinstance(v,bool)})
