"""Actual watcher alias lifecycle and scoped/manual authority controls (Linux)."""
import argparse,hashlib,json,os,signal,sqlite3,subprocess,sys,tempfile,time
from pathlib import Path
def run(binary):
    assert sys.platform=='linux','hardlink notification control requires Linux'
    binary=binary.resolve()
    sha=hashlib.file_digest(binary.open('rb'),'sha256').hexdigest()
    results={}
    with tempfile.TemporaryDirectory(prefix='watch-alias27-') as tmp:
        t=Path(tmp);root=t/'checkout';root.mkdir();db=t/'graph';alias=t/'alias.ts';log=t/'watch.log'
        home=t/'home';home.mkdir()
        env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_','GIT_'))}
        env.update(HOME=str(home),XDG_CONFIG_HOME=str(home),XDG_CACHE_HOME=str(home/'cache'),SPANNERCG_NO_WATCH='0',SPANNERCG_FORCE_WATCH='0')
        base=[binary,'--db',db,'--repo','r']
        def cmd(*args,ok=True):
            p=subprocess.run([*base,*args],cwd=root,env=env,capture_output=True,text=True,timeout=12)
            if ok:assert p.returncode==0,(args,p.stderr);return json.loads(p.stdout)
            assert p.returncode!=0,(args,p.stdout);return p.stderr
        def status():return cmd('status')
        def names(s):return {n['name'] for n in cmd('query',s)['nodes']}
        def logtext():return log.read_text()
        def until(predicate,why,seconds=12):
            end=time.monotonic()+seconds
            while time.monotonic()<end:
                x=predicate()
                if x:return x
                time.sleep(.035)
            raise AssertionError(why+'\n'+logtext()[-2000:])
        def pin():
            c=sqlite3.connect('file:'+str(db)+'?mode=ro',uri=True)
            c.execute('BEGIN')
            return c
        def rows(c):
            return {k:c.execute(sql).fetchall()for k,sql in {
                'repo':"select id,revision,indexed_at from repo order by id",
                'file':"select repo,path,language,data,source from file order by repo,path",
                'node':"select repo,id,data from node order by repo,id",
                'edge':"select repo,src,dst,kind,line,col,provenance from edge order by repo,src,dst,kind,line,col,provenance",
                'evidence':"select repo,data from derivation_evidence order by repo",
                'provenance':"select repo,data from provenance order by repo",
                'scan':"select repo,revision,data from publication_scan order by repo"
            }.items()}
        def callers(symbol):
            ns=cmd('query',symbol)['nodes'];hits=[n for n in ns if n['name']==symbol and n['filePath']=='api.ts'];assert len(hits)==1,ns
            n=hits[0];r=cmd('callers',n['id']);assert not r['truncated'] and r['root']['id']==n['id']
            ids={e['from']['id']for e in r['edges']if e['kind']=='calls' and e['to']=={'repo':'r','id':n['id']}and e['from']['repo']=='r'}
            return sorted(x['filePath']for x in r['nodes']if x['id']in ids)
        api=root/'api.ts';entry=root/'entry.ts';decoy=root/'decoy.ts'
        api.write_text('export function oldSymbol(){return 1}\n')
        entry.write_text('import {oldSymbol} from "./api";\nexport function realCaller(){return oldSymbol()}\n')
        decoy.write_text('export function realCaller(){return 0}\n')
        # Watch starts with no aliases; newly added outside-name link has no special enrollment.
        with log.open('wb') as err:
            p=subprocess.Popen([*base,'watch',root,'--debounce-ms','75','--reconcile-secs','3600'],cwd=root,env=env,stderr=err,stdout=subprocess.DEVNULL)
            old=None
            try:
                until(lambda:'watch ready' in logtext(),'watch not ready')
                assert p.poll() is None and callers('oldSymbol')==['entry.ts']
                rev=status()['revision'];old=pin();prior=rows(old)
                os.link(api,alias)
                # Isolate a possible metadata notification from actual outside-name writes.
                for _ in range(12):
                    assert status()['revision']==rev and p.poll() is None
                    time.sleep(.05)
                alias.write_text('export function viaAlias(){return 2}\n')
                assert api.read_text()==alias.read_text() and api.stat().st_nlink==2
                for _ in range(12):
                    assert status()['revision']==rev and 'viaAlias' not in names('viaAlias') and p.poll() is None
                    time.sleep(.05)
                results['new_alias_without_inroot_notification_remains_unobserved']=True
                fault=sqlite3.connect(db,isolation_level=None)
                try:
                    fault.execute("CREATE TRIGGER reject_alias_publication BEFORE INSERT ON provenance WHEN NEW.repo='r' BEGIN SELECT RAISE(ABORT,'controlled alias transaction fault'); END;")
                    entry.write_text('import {viaAlias} from "./api";\nexport function realCaller(){return viaAlias()}\n')
                    until(lambda:'controlled alias transaction fault' in logtext(),'no actual attempted transaction failure')
                    assert status()['revision']==rev and rows(old)==prior
                    fresh=pin()
                    try:assert rows(fresh)==prior
                    finally:fresh.close()
                    fault.execute('DROP TRIGGER reject_alias_publication')
                    # No further checkout notification: bounded retry must reconcile this queued signal.
                    until(lambda:status()['revision']!=rev and 'viaAlias' in names('viaAlias'),'alias reconciliation did not retry')
                    now=status()['revision']
                    until(lambda:'revision='+json.dumps(now)+' mode=full' in logtext(),'actual publication not labeled full')
                    assert rows(old)==prior and callers('viaAlias')==['entry.ts']
                    results['full_fallback_sql_abort_old_and_fresh_reader_then_queued_repair']=True
                finally:fault.close()
                # Break only through the outside alias, then unlink it. The next scoped sample
                # sees one link, not a proof of fresh content. Unselected broken source is NOT read.
                alias.write_text('export function broken( {\n')
                alias.unlink();assert api.stat().st_nlink==1
                for _ in range(12):
                    assert status()['revision']==now and p.poll() is None
                    time.sleep(.05)
                entry.write_text('import {viaAlias} from "./api";\nexport function revisedCaller(){return viaAlias()}\n')
                until(lambda:'revisedCaller' in names('revisedCaller'),'scope did not restore after alias unlink')
                scoped=status()['revision']
                until(lambda:'revision='+json.dumps(scoped)+' mode=scoped' in logtext(),'restored publication not labeled scoped')
                assert scoped!=now and callers('viaAlias')==['entry.ts'] and rows(old)==prior
                results['unlink_restores_scoped_and_unselected_dirty_source_not_read']=True
            finally:
                if old:old.close()
                if p.poll() is None:p.send_signal(signal.SIGTERM)
                try:code=p.wait(timeout=10)
                except subprocess.TimeoutExpired:p.kill();p.wait();raise
            assert code==0 and not cmd('writer-status')['writerActive']
        # Strict full default remains atomic on genuinely malformed source.
        scoped=status()['revision'];cmd('sync',root,ok=False)
        assert status()['revision']==scoped
        api.write_text('export function viaAlias(){return 2}\n')
        cmd('sync',root)
        stable=status()['revision']
        # A manual scoped request still selects ONLY the named source even if the linked
        # unselected file is dirty. A selected hard link is an error, not implicit full.
        os.link(api,alias);alias.write_text('export function newViaAlias(){return 3}\n')
        entry.write_text('import {viaAlias} from "./api";\nexport function manualCaller(){return viaAlias()}\n')
        selected=cmd('sync',root,'--path','entry.ts')
        assert selected['sourceChanges']['filesChecked']==1 and selected['published']
        assert 'newViaAlias' not in names('newViaAlias') and 'manualCaller' in names('manualCaller')
        next_rev=status()['revision']
        err=cmd('sync',root,'--path','api.ts',ok=False)
        assert 'regular file' in err and status()['revision']==next_rev
        cmd('sync',root);assert 'newViaAlias' in names('newViaAlias')
        results['manual_selected_scope_and_strict_full_default_preserved']=True
        # The same inode policy is NOT permission to load linked config or follow symlink.
        private=t/'private.ts';private.write_text('export function neverOutsideRead(){return 15}\n')
        (root/'symlink.ts').symlink_to(private)
        cmd('sync',root);assert 'neverOutsideRead' not in names('neverOutsideRead')
        before=status()['revision'];config=t/'foreign.json';config.write_text('{}')
        os.link(config,root/'spannercg.json')
        assert cmd('sync',root,ok=False) and status()['revision']==before
        results['outside_symlink_and_linked_config_remain_refused']=True
    assert hashlib.file_digest(binary.open('rb'),'sha256').hexdigest()==sha
    return {'binary_sha256':sha,'driver_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),'observations':results}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--cli',required=True,type=Path);p.add_argument('--out',required=True,type=Path)
    a=p.parse_args();d=run(a.cli);a.out.write_text(json.dumps(d,indent=2)+'\n');print(json.dumps(d))
