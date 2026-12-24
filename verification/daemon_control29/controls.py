"""Real, isolated owner control, two daemon generations and SQLite rollback.

Only children created here are signalled; no ambient daemon lookup. Requires an
actual local TCP loopback endpoint and Unix advisory locks. No source or path
from the temporary fixture is included in the resulting receipt.
"""
import argparse
import hashlib
import json
import os
import re
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from contextlib import closing
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'mcp_scope'))
from ordered import exchange


def digest(path):
    with Path(path).open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def poll(callback, predicate, why, seconds=15):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        value = callback()
        if predicate(value):
            return value
        time.sleep(.035)
    raise AssertionError(why)


def measure(cli):
    cli = cli.resolve()
    binary = digest(cli)
    checks = {}
    def checked(name, condition):
        assert name not in checks and condition, name
        checks[name] = True

    with tempfile.TemporaryDirectory(prefix='cw29-owner-control-') as tmp:
        t = Path(tmp).resolve()
        home = t / 'home'; home.mkdir()
        env = {k:v for k,v in os.environ.items() if not k.startswith(('GIT_', 'SPANNERCG_', 'CODEWEAVE_', 'GOOGLE_', 'CLOUDSDK_'))}
        env.update(HOME=str(home), XDG_CONFIG_HOME=str(home/'cfg'), XDG_CACHE_HOME=str(home/'cache'))
        a, b, peer = [t/n for n in ('checkout-a', 'checkout-b', 'sibling')]
        for p in (a,b,peer): p.mkdir()
        db = t/'graph-a.sqlite'; other = t/'graph-b.sqlite'
        control = t/'control-a'; second = t/'control-b'; empty = t/'unused-control'
        for p in (control, second, empty): p.mkdir(mode=0o700)
        token = t/'token'; token.write_text('fixture-local-read-token-012345678901234567890123456789'); token.chmod(0o600)
        children=[]
        source = a/'a.ts'; unrelated=b/'b.ts'; sibling=peer/'s.ts'
        source.write_text('export function entrySymbol(){return 1}\n')
        unrelated.write_text('export function otherSymbol(){return 1}\n')
        sibling.write_text('export function siblingSymbol(){return 1}\n')
        def argv(*args, archive=db, repo='r'):
            return [str(cli),'--db',str(archive),'--repo',repo,'--json',*map(str,args)]
        def call(*args, archive=db, repo='r', ok=True):
            proc=subprocess.run(argv(*args,archive=archive,repo=repo),env=env,cwd=t,capture_output=True,text=True,timeout=25)
            assert (proc.returncode==0)==ok,(args,proc.stderr,proc.stdout)
            return json.loads(proc.stdout) if ok else proc.stderr
        def state(directory=control, ok=True):
            # Even a nonexistent --db passed to this command is non-authoritative.
            return call('daemon-status','--control-dir',directory,archive=t/'never-opened.sqlite',ok=ok)
        def stop(directory,run,wait=10,yes=True,ok=True):
            return call('daemon-stop','--control-dir',directory,'--run-id',run,'--wait-secs',wait,*(['--yes']if yes else[]),ok=ok,archive=t/'never-opened.sqlite')
        def daemon_args(root,directory,listen='127.0.0.1:0',queue=False,tokenfile=token):
            return ['daemon',root,'--listen',listen,'--token-file',tokenfile,'--control-dir',directory,'--debounce-ms','75','--reconcile-secs','3600',*(['--queue-reads']if queue else[])]
        def launch(root,directory,archive=db,repo='r',queue=False):
            path=t/f'child-{len(children)}.log'
            with path.open('wb') as log:
                p=subprocess.Popen(argv(*daemon_args(root,directory,queue=queue),archive=archive,repo=repo),cwd=t,env=env,stdout=subprocess.DEVNULL,stderr=log)
            children.append(p)
            def ready():
                assert p.poll() is None, ('daemon exited before ready',path.read_text())
                return path.read_text()
            log=poll(ready,lambda x: 'watch ready' in x and re.search(r'http://127\.0\.0\.1:\d+/mcp',x),'real daemon did not become ready',30)
            url=re.search(r'http://127\.0\.0\.1:\d+/mcp',log)[0]
            s=state(directory)
            assert s['state']=='ready' and s['verifiedGeneration'] and s['repo']==repo
            assert re.fullmatch(r'[0-9a-f]{32}',s['runId']) and re.fullmatch(r'[0-9a-f]{64}',s['archiveBinding'])
            assert str(t) not in json.dumps(s) and token.read_text() not in json.dumps(s) and 'pid' not in s
            return p,url,s['runId'],path
        def connect(path,readonly=False):
            return sqlite3.connect(path.as_uri()+'?mode='+('ro' if readonly else 'rw'),uri=True,isolation_level=None,timeout=.5)
        def rows(c):
            return {k:c.execute(sql).fetchall()for k,sql in {
                'repo':'select id,revision,indexed_at from repo order by id',
                'file':'select repo,path,language,data,source from file order by repo,path',
                'node':'select repo,id,data from node order by repo,id',
                'edge':'select repo,src,dst,kind,line,col,provenance from edge order by repo,src,dst,kind,line,col,provenance',
                'provenance':'select repo,data from provenance order by repo',
                'evidence':'select repo,data from derivation_evidence order by repo',
                'scan':'select repo,revision,data from publication_scan order by repo',
            }.items()}
        def fresh_rows(path):
            with closing(connect(path,True)) as c: return rows(c)
        def read(url,repo='r',query='entrySymbol'):
            frames=[{'id':1,'method':'initialize','params':{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'owner-control-test','version':'1'}}},{'method':'notifications/initialized','params':{}},{'id':2,'method':'tools/list','params':{}},{'id':3,'method':'tools/call','params':{'name':'spannercg_explore','arguments':{'repo':repo,'query':query}}}]
            init,catalog,reply=exchange([cli,'connect','--url',url,'--token-file',token],frames,env=env,cwd=t)
            assert init['result']['protocolVersion']=='2025-11-25'
            assert [r['name'] for r in catalog['result']['tools']]==['spannercg_explore']
            r=reply['result'];assert not r.get('isError'),r
            return json.loads(r['content'][0]['text']),r.get('_meta',{}).get('codeweave/watch')
        def names(s,archive=db):
            return {n['name'] for n in call('query',s,archive=archive)['nodes']}
        def revision(archive=db):return call('status',archive=archive)['revision']
        try:
            s=state(empty)
            assert s['state']=='inactive' and not s['verifiedGeneration']
            stop(empty,'a'*32,yes=False,ok=False);stop(empty,'a'*32,wait=0,ok=False)
            checked('empty_readonly_status_and_confirmation_no_created_state',not list(empty.iterdir()) and not (t/'never-opened.sqlite').exists())

            # Bind a real occupied endpoint before startup, not a predicted port.
            with socket.socket(socket.AF_INET,socket.SOCK_STREAM) as occupied:
                occupied.bind(('127.0.0.1',0));occupied.listen(1)
                failure=call(*daemon_args(a,empty,f'127.0.0.1:{occupied.getsockname()[1]}'),archive=t/'rejected.sqlite',ok=False)
                checked('actual_tcp_bind_failure_precedes_control_and_archive_creation',('address already in use' in failure.lower() or 'os error 98' in failure.lower() or 'os error 48' in failure.lower()) and not list(empty.iterdir()) and not list(t.glob('rejected.sqlite*')))

            # Scope and unsafe fixed leaves fail before obtaining graph authority.
            denied=t/'denied.sqlite';bad=t/'bad-control';bad.mkdir(mode=0o755)
            call(*daemon_args(a,bad),archive=denied,ok=False)
            state(bad,ok=False); alias=t/'alias-control';alias.symlink_to(empty,target_is_directory=True)
            state(alias,ok=False);call(*daemon_args(a,alias),archive=denied,ok=False)
            inside=a/'private';inside.mkdir(mode=0o700)
            call(*daemon_args(a,inside),archive=denied,ok=False)
            call(*daemon_args(a,empty),archive=empty/'forbidden.sqlite',ok=False)
            inner_token=empty/'private-token';inner_token.write_bytes(token.read_bytes());inner_token.chmod(0o600)
            call(*daemon_args(a,empty,tokenfile=inner_token),archive=denied,ok=False);inner_token.unlink()
            sentinel=t/'sentinel';sentinel.write_text('foreign leaf sentinel');sentinel.chmod(0o600)
            badleaf=empty/'supervisor.lock';os.link(sentinel,badleaf)
            state(empty,ok=False);call(*daemon_args(a,empty),archive=denied,ok=False)
            assert sentinel.read_text()=='foreign leaf sentinel' and badleaf.stat().st_nlink==2
            badleaf.unlink();badleaf.symlink_to(sentinel)
            state(empty,ok=False);call(*daemon_args(a,empty),archive=denied,ok=False);badleaf.unlink()
            ticket=empty/'ready.json';ticket.write_text('{}\n');ticket.chmod(0o600)
            state(empty,ok=False);call(*daemon_args(a,empty),archive=denied,ok=False)
            assert ticket.read_text()=='{}\n' and not (empty/'supervisor.lock').exists()
            ticket.unlink()
            checked('unsafe_control_scope_links_and_unknown_records_refuse_without_writer',sentinel.read_text()=='foreign leaf sentinel' and not list(t.glob('denied.sqlite*')) and not list(empty.iterdir()) and not list(inside.iterdir()))

            call('index',a);call('index',peer,repo='sibling');call('index',b,archive=other)
            p,url,run_id,log=launch(a,control)
            payload,meta=read(url)
            checked('verified_generation_real_authenticated_mcp_and_no_control_tool',any(n['name']=='entrySymbol' for n in payload['nodes']) and meta and meta['observationIsNotFreshnessProof'])
            off=url.removesuffix('/mcp')+'/daemon-stop'
            request=urllib.request.Request(off,method='POST',data=json.dumps({'runId':run_id}).encode(),headers={'Authorization':'Bearer '+token.read_text(),'Content-Type':'application/json'})
            try:
                with urllib.request.urlopen(request,timeout=3) as reply: http_code=reply.status
            except urllib.error.HTTPError as e: http_code=e.code
            assert http_code in (404,405),http_code
            checked('read_token_does_not_authorize_stop_route',state()['state']=='ready' and p.poll() is None)
            # One-shot CLI writer really holds the kernel lease under SQLite contention;
            # it does not become an owner daemon or share the private control directory.
            with closing(connect(other)) as locker:
                locker.execute('BEGIN IMMEDIATE')
                unrelated.write_text('export function newOther(){return 2}\n')
                writer=subprocess.Popen(argv('sync',b,archive=other),cwd=t,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True);children.append(writer)
                poll(lambda:call('writer-status',archive=other),lambda v:v['writerActive'],'ordinary CLI did not hold writer lease',3)
                assert state(second)['state']=='inactive' and not list(second.iterdir())
                locker.execute('ROLLBACK')
                stdout,stderr=writer.communicate(timeout=10);assert writer.returncode==0,(stdout,stderr)
            checked('actual_oneshot_writer_is_not_a_daemon',not call('writer-status',archive=other)['writerActive'] and 'newOther' in names('newOther',other))
            other_p,other_url,other_id,other_log=launch(b,second,archive=other,queue=True)
            assert other_id!=run_id
            three=t/'third.sqlite';call(*daemon_args(a,control),archive=three,ok=False)
            assert not list(t.glob('third.sqlite*')) and state()['runId']==run_id
            call(*daemon_args(a,empty),archive=db,ok=False)
            checked('second_daemon_independent_and_same_generation_or_archive_cannot_take_over',state(empty)['state']=='inactive' and state(second)['runId']==other_id and p.poll() is None and other_p.poll() is None)

            # A real transaction failed by a stored trigger, while the actual watcher
            # is waiting on a competing SQLite write. Stop must be accepted as intent,
            # not credited as stopped until this queued attempt and service drain end.
            stable=revision();prior=fresh_rows(db)
            with closing(connect(db,True)) as pinned,closing(connect(db)) as fault:
                pinned.execute('BEGIN');assert rows(pinned)==prior
                fault.execute("CREATE TRIGGER reject_owner_control BEFORE INSERT ON provenance WHEN NEW.repo='r' BEGIN SELECT RAISE(ABORT,'controlled daemon publication fault'); END")
                fault.execute('BEGIN IMMEDIATE')
                try:
                    source.write_text('export function failedSymbol(){return 9}\n')
                    polled=poll(lambda:read(url),lambda v:v[1] and v[1]['publicationRunning'],'actual watcher never entered publication',3.3)
                    assert polled[0]['revision']==stable
                    request=stop(control,run_id,wait=0)
                    assert request=={'runId':run_id,'state':'requested','confirmed':False},request
                    assert state()['state']=='stopRequested' and call('writer-status')['writerActive']
                    same=stop(control,run_id,wait=0)
                    assert same==request
                    waiter=subprocess.Popen(argv('daemon-stop','--control-dir',control,'--run-id',run_id,'--yes','--wait-secs',10),cwd=t,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True);children.append(waiter)
                    # Confirm the wait process is still waiting while the lock is held.
                    time.sleep(.12);assert waiter.poll() is None
                finally:
                    fault.execute('ROLLBACK')
                out,err=waiter.communicate(timeout=15);assert waiter.returncode==0,(out,err)
                assert json.loads(out)=={'runId':run_id,'state':'stopped','confirmed':True}
                assert p.wait(timeout=10)==0 and state()['state']=='inactive' and not call('writer-status')['writerActive']
                assert 'controlled daemon publication fault' in log.read_text()
                assert rows(pinned)==prior and fresh_rows(db)==prior
                checked('actual_inflight_sqlite_failure_drains_and_preserves_old_and_fresh_reads',revision()==stable and 'failedSymbol' not in names('failedSymbol'))
                fault.execute('DROP TRIGGER reject_owner_control')
                fixed=call('sync',a);assert fixed['published'] and revision()!=stable and rows(pinned)==prior
                independent=t/'fresh.sqlite';copy=call('index',a,archive=independent)
                checked('manual_repair_matches_independent_full_index_and_pinned_reader_unchanged',copy['revision']==revision() and 'failedSymbol' in names('failedSymbol') and names('failedSymbol',independent)==names('failedSymbol') and rows(pinned)==prior)
            checked('stopping_one_generation_does_not_stop_other_readable_daemon',state(second)['runId']==other_id and other_p.poll() is None and any(n['name']=='newOther' for n in read(other_url,query='newOther')[0]['nodes']))

            # Abrupt termination of OUR child with a pending intent; the next run
            # must not inherit that intent even if its exact old filename returns.
            p,url,crashed,log=launch(a,control)
            assert crashed!=run_id
            p.send_signal(signal.SIGSTOP)
            request=stop(control,crashed,wait=0);assert request['confirmed'] is False
            old_intent=control/f'stop.{crashed}.json';saved=old_intent.read_bytes()
            p.kill();assert p.wait(timeout=8)==-signal.SIGKILL
            assert state()['state']=='inactive' and not call('writer-status')['writerActive']
            pre_restart=fresh_rows(db)
            p,url,new_run,log=launch(a,control)
            assert new_run not in (run_id,crashed) and not old_intent.exists()
            old_intent.write_bytes(saved);old_intent.chmod(0o600)
            stop(control,crashed,wait=0,ok=False)
            time.sleep(.4)
            checked('crash_releases_lock_restart_rotates_generation_and_stale_intent_ignored',state()['runId']==new_run and state()['state']=='ready' and p.poll() is None and fresh_rows(db)==pre_restart)
            before_replace=fresh_rows(db)
            moved=t/'moved-control';control.rename(moved);control.mkdir(mode=0o700)
            foreign=control/'foreign-note';foreign.write_text('unrelated replacement directory')
            assert p.wait(timeout=12)!=0
            assert foreign.read_text()=='unrelated replacement directory' and sorted(x.name for x in control.iterdir())==['foreign-note']
            assert fresh_rows(db)==before_replace and not call('writer-status')['writerActive']
            foreign.unlink();control.rmdir();moved.rename(control)
            checked('control_directory_replacement_revokes_only_own_run_without_foreign_mutation',state()['state']=='inactive' and state(second)['runId']==other_id and other_p.poll() is None)
            done=stop(second,other_id)
            checked('independent_other_generation_gracefully_stopped',done['confirmed'] and other_p.wait(timeout=10)==0 and state(second)['state']=='inactive' and not call('writer-status',archive=other)['writerActive'])
            checked('status_stop_never_created_selected_absent_archive',not list(t.glob('never-opened.sqlite*')))
        finally:
            for child in reversed(children):
                if child.poll() is None:
                    child.kill()
                child.wait(timeout=10)
    assert binary==digest(cli)
    return {'binary_sha256':binary,'driver_sha256':digest(Path(__file__)),'transport_sha256':digest(HERE.parent/'mcp_scope/ordered.py'),'observations':checks}

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--cli',required=True,type=Path);p.add_argument('--out',required=True,type=Path);a=p.parse_args()
    result=measure(a.cli);a.out.write_text(json.dumps(result,indent=2)+'\n');print(f"{len(result['observations'])} real owner daemon controls passed")
