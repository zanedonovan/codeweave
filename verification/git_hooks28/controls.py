"""Actual isolated Git operations, bound SQLite publication/rollback and hook ownership."""
import argparse,fcntl,hashlib,json,os,sqlite3,stat,subprocess,tempfile
from contextlib import closing
from pathlib import Path
HOOKS=('post-commit','post-merge','post-checkout')
def measure(cli):
    cli=cli.resolve();digest=hashlib.file_digest(cli.open('rb'),'sha256').hexdigest()
    result={}
    with tempfile.TemporaryDirectory(prefix='cw-git-hooks28-') as tmp:
        t=Path(tmp).resolve();home=t/'home';home.mkdir()
        env={k:v for k,v in os.environ.items() if not k.startswith(('GIT_','SPANNERCG_','CODEWEAVE_'))}
        env.update(HOME=str(home),XDG_CONFIG_HOME=str(home),XDG_CACHE_HOME=str(home/'cache'),GIT_CONFIG_NOSYSTEM='1',GIT_CONFIG_GLOBAL=os.devnull)
        root=t/"checkout '$(printf NOT_EXPANDED)";root.mkdir()
        db=t/"archive 'graph";rid="fixture ';echo not-expanded"
        def git(*args,where=root,ok=True):
            p=subprocess.run(['/usr/bin/git',*args],cwd=where,env=env,capture_output=True,text=True,timeout=45)
            assert (p.returncode==0)==ok,(args,p.stderr)
            return p
        def call(*args,archive=db,where=root,repo=rid,ok=True):
            p=subprocess.run([cli,'--db',archive,'--repo',repo,*args],cwd=where,env=env,capture_output=True,text=True,timeout=45)
            assert (p.returncode==0)==ok,(args,p.stderr,p.stdout)
            return json.loads(p.stdout) if ok else p.stderr
        def hook(action,*args,archive=db,where=root,repo=rid,ok=True):
            return call('git-hooks',where,'--action',action,*args,archive=archive,where=where,repo=repo,ok=ok)
        def new_repo(where):
            git('init','-q','-b','main',where=where)
            git('config','maintenance.auto','false',where=where);git('config','gc.auto','0',where=where)
            git('config','user.name','fixture',where=where);git('config','user.email','fixture@localhost',where=where)
        def connect(path=db,ro=False):
            return sqlite3.connect(path.as_uri()+'?mode='+('ro'if ro else'rw'),uri=True,isolation_level=None)
        def pin(path=db):
            c=connect(path,True);c.execute('BEGIN');return c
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
        def names(s,archive=db):
            return {n['name'] for n in call('query',s,archive=archive)['nodes']}
        def rev(archive=db):
            return call('status',archive=archive)['revision']
        def source(symbol):
            (root/'entry.ts').write_text(f'export function {symbol}(){{return 1}}\n')
        def commit(message):
            git('add','entry.ts')
            return git('commit','-qm',message)
        def verify_symbol(symbol):
            assert symbol in names(symbol)
            with closing(connect(ro=True)) as c:
                assert c.execute("select count(*) from file where path='ignored.ts'").fetchone()==(0,)
                assert c.execute('select count(*) from file where source is not null').fetchone()==(0,)
        new_repo(root)
        source('initialSymbol')
        (root/'ignored.ts').write_text('export function ignoredDecoy(){return 2}\n')
        git('add','.');git('commit','-qm','initial')
        before=call('index',root,'--exclude','ignored.ts')
        assert before['published'];verify_symbol('initialSymbol')
        hd=root/'.git/hooks';u=hd/'post-commit'
        original=b"#!/bin/sh\nprintf '%s\\n' 'existing hook ran' >> \"$HOME/user-hook.log\"\n# trailing spaces preserved  "
        u.write_bytes(original);u.chmod(0o750)
        original_inode=u.stat().st_ino
        assert hook('status')['installed']==[]
        plan=hook('install','--exclude','ignored.ts')
        assert sorted(plan['planned'])==sorted(HOOKS) and not plan['written'] and u.read_bytes()==original and u.stat().st_ino==original_inode
        assert not (root/'.git/.codeweave-git-hooks.lock').exists() and not (hd/'post-checkout').exists()
        result['dry_run_status_no_hook_or_lock_write']=True
        applied=hook('install','--exclude','ignored.ts','--apply')
        assert sorted(applied['changed'])==sorted(HOOKS) and sorted(applied['installed'])==sorted(HOOKS)
        observed={n:((hd/n).read_bytes(),(hd/n).stat().st_ino,stat.S_IMODE((hd/n).stat().st_mode))for n in HOOKS}
        assert observed['post-commit'][2]==0o750 and observed['post-commit'][0].endswith(original.split(b'\n',1)[1])
        assert all(m&stat.S_IXUSR for _,_,m in observed.values())
        assert not hook('install','--exclude','ignored.ts','--apply')['written']
        assert observed=={n:((hd/n).read_bytes(),(hd/n).stat().st_ino,stat.S_IMODE((hd/n).stat().st_mode))for n in HOOKS}
        # Different profile must not overwrite previously approved executable/arguments.
        hook('install','--apply',ok=False)
        result['explicit_install_exact_idempotence_and_profile_cas']=True
        old=pin();snapshot=rows(old);initial=rev()
        try:
            source('commitSymbol');p=commit('actual post-commit')
            assert 'Codeweave refresh failed' not in p.stderr and rev()!=initial
            verify_symbol('commitSymbol');assert rows(old)==snapshot
            assert (home/'user-hook.log').read_text().splitlines()==['existing hook ran']
            result['actual_post_commit_pinned_view_and_shell_literal_paths']=True
            committed=rev()
            git('switch','-qc','feature');source('branchSymbol');commit('feature')
            verify_symbol('branchSymbol');assert rev()!=committed
            p=git('switch','-q','main')
            assert 'Codeweave refresh failed' not in p.stderr
            verify_symbol('commitSymbol');assert rev()==committed
            p=git('merge','--no-ff','-qm','actual post-merge','feature')
            assert 'Codeweave refresh failed' not in p.stderr
            verify_symbol('branchSymbol');assert rev()!=committed
            result['actual_post_checkout_and_merge']=True
            stable=rev()
            with closing(connect()) as fault:
                fault.execute("CREATE TRIGGER reject_hook BEFORE INSERT ON provenance BEGIN SELECT RAISE(ABORT,'controlled hook publication failure'); END")
                fresh_before=rows(fault)
                n=len((home/'user-hook.log').read_text().splitlines())
                source('rollbackSymbol');p=commit('publication fault')
                assert len((home/'user-hook.log').read_text().splitlines())==n+1
                assert 'Codeweave refresh failed' in p.stderr and rev()==stable
                assert rows(fault)==fresh_before and rows(old)==snapshot and 'rollbackSymbol' not in names('rollbackSymbol')
                fault.execute('DROP TRIGGER reject_hook')
            p=git('commit','--allow-empty','-qm','repair by real Git event')
            assert 'Codeweave refresh failed' not in p.stderr and rev()!=stable
            verify_symbol('rollbackSymbol');assert rows(old)==snapshot
            result['actual_sqlite_abort_old_fresh_reader_then_git_recovery']=True
            stable=rev()
            with open(str(db)+'.writer.lock','rb+') as lock:
                fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
                assert call('writer-status')['writerActive']
                n=len((home/'user-hook.log').read_text().splitlines())
                source('busySymbol');p=commit('cooperating busy writer')
                assert len((home/'user-hook.log').read_text().splitlines())==n+1
                assert 'Codeweave refresh failed' in p.stderr and rev()==stable and 'busySymbol' not in names('busySymbol')
            assert not call('writer-status')['writerActive']
            p=git('commit','--allow-empty','-qm','after lease release')
            assert 'Codeweave refresh failed' not in p.stderr
            verify_symbol('busySymbol')
            result['real_busy_cooperating_writer_no_implicit_retry_then_event']=True
        finally:old.close()
        fresh=t/'fresh.sqlite'
        f=call('index',root,'--exclude','ignored.ts',archive=fresh)
        assert f['revision']==rev() and names('busySymbol',fresh)==names('busySymbol')
        result['warm_graph_matches_independent_full_index']=True
        # A physically different but otherwise correctly scoped valid SQLite copy
        # cannot become the old managed hook's implicit new authority.
        with closing(connect()) as c:
            c.execute('PRAGMA wal_checkpoint(TRUNCATE)')
        repl=t/'replacement'
        with closing(connect()) as c, closing(sqlite3.connect(repl)) as other:c.backup(other)
        saved=t/'saved'
        moved=[]
        for suffix in ('','-wal','-shm','-journal'):
            orig=Path(str(db)+suffix)
            if orig.exists():
                dst=Path(str(saved)+suffix);orig.rename(dst);moved.append((orig,dst))
        try:
            repl.rename(db)
            copybytes=db.read_bytes();copyino=db.stat().st_ino
            source('replacementShouldNotGet');p=commit('replacement not authorized')
            assert 'Codeweave refresh failed' in p.stderr and db.read_bytes()==copybytes and db.stat().st_ino==copyino
            for suffix in ('-wal','-shm','-journal'):assert not Path(str(db)+suffix).exists()
            db.unlink()
            p=git('commit','--allow-empty','-qm','missing archive')
            assert 'Codeweave refresh failed' in p.stderr and not db.exists()
            result['replacement_and_missing_archive_refuse_before_write']=True
            # Explicit removal still restores exact original user hook, without
            # archive access. Newly owned hooks alone are removed.
            preview=hook('remove');assert sorted(preview['planned'])==sorted(HOOKS) and all((hd/n).exists()for n in HOOKS)
            removed=hook('remove','--apply');assert sorted(removed['changed'])==sorted(HOOKS)
            assert u.read_bytes()==original and stat.S_IMODE(u.stat().st_mode)==0o750
            assert not (hd/'post-merge').exists() and not (hd/'post-checkout').exists() and not db.exists()
            assert hook('status')['installed']==[]
            n=len((home/'user-hook.log').read_text().splitlines())
            git('commit','--allow-empty','-qm','only original hook remains')
            assert len((home/'user-hook.log').read_text().splitlines())==n+1 and not db.exists()
            result['exact_uninstall_while_archive_missing_and_user_hook_actually_runs']=True
        finally:
            for orig,dst in moved:
                assert not orig.exists();dst.rename(orig)
        # Second known valid checkout/DB exercises authority/config and all-file
        # preflight negatives without touching any user's repo or home.
        alt=t/'another';alt.mkdir();otherdb=t/'other.sqlite'
        new_repo(alt)
        (alt/'a.ts').write_text('export function originalOther(){return 1}\n')
        git('add','.',where=alt);git('commit','-qm','initial',where=alt)
        otherhd=alt/'.git/hooks';last=otherhd/'post-checkout'
        touched=otherhd/'post-commit'
        hook('install','--apply',archive=otherdb,where=alt,ok=False)
        assert not otherdb.exists() and not touched.exists() and not (alt/'.git/.codeweave-git-hooks.lock').exists()
        # A real foreign SQLite format is not initialization or migration authority.
        with closing(sqlite3.connect(otherdb)) as foreign:
            foreign.execute('PRAGMA application_id=1234')
            foreign.execute('CREATE TABLE control(value TEXT)')
            foreign.execute("INSERT INTO control VALUES('unrelated data')")
            foreign.commit()
        original_foreign=otherdb.read_bytes()
        hook('install','--apply',archive=otherdb,where=alt,ok=False)
        assert otherdb.read_bytes()==original_foreign and not touched.exists() and not (alt/'.git/.codeweave-git-hooks.lock').exists()
        otherdb.unlink()
        call('index',alt,archive=otherdb,where=alt)
        outside=t/'outside-hook';outside.write_bytes(b'outside sentinel')
        for kind in ('symlink','hardlink','nonexec','foreign-marker','malformed-prefix'):
            if kind=='symlink':last.symlink_to(outside)
            elif kind=='hardlink':os.link(outside,last)
            else:
                last.write_text('#!/bin/sh\n'+(''if kind=='nonexec'else '# >>> spannercg sync hook >>>\n'if kind=='foreign-marker'else '# >>> codeweave git sync v1 >>>\n'))
                last.chmod(0o600 if kind=='nonexec' else 0o700)
            hook('install','--apply',archive=otherdb,where=alt,ok=False)
            assert not touched.exists() and outside.read_bytes()==b'outside sentinel'
            last.unlink()
        cfg=alt/'.git/config';cfg_saved=t/'saved-config';cfg.rename(cfg_saved);cfg.symlink_to(cfg_saved)
        hook('install','--apply',archive=otherdb,where=alt,ok=False);assert not touched.exists()
        cfg.unlink();cfg_saved.rename(cfg)
        alt_mode=stat.S_IMODE(alt.stat().st_mode);alt.chmod(alt_mode|stat.S_IWGRP)
        hook('install','--apply',archive=otherdb,where=alt,ok=False);assert not touched.exists()
        alt.chmod(alt_mode)
        # Git configuration includes are an explicit refusal, not permission
        # to read another config; this is a benign fixed temporary sentinel.
        included=t/'outside-config';included.write_text('[core]\n hooksPath=/outside\n')
        git('config','--local','--no-includes','include.path',str(included),where=alt)
        hook('install','--apply',archive=otherdb,where=alt,ok=False);assert not touched.exists()
        git('config','--local','--no-includes','--unset','include.path',where=alt)
        git('config','core.hooksPath',str(t),where=alt)
        hook('install','--apply',archive=otherdb,where=alt,ok=False);assert not (t/'post-commit').exists()
        git('config','--unset','core.hooksPath',where=alt)
        # A known Git linked worktree shares administrative hooks. Refuse even
        # from the ordinary main checkout while its shared admin exists.
        linked=t/'linked';git('worktree','add','-qb','linked',str(linked),where=alt)
        hook('install','--apply',archive=otherdb,where=alt,ok=False)
        hook('install','--apply',archive=otherdb,where=linked,ok=False)
        git('worktree','remove',str(linked),where=alt)
        shared=alt/'.git/worktrees'
        if shared.exists():shared.rmdir()
        result['all_file_preflight_unsafe_markers_links_external_and_shared_roots']=True
        husky=alt/'.husky';husky.mkdir()
        git('config','core.hooksPath','.husky',where=alt)
        hook('install','--apply','--hook','post-commit','--store-source',archive=otherdb,where=alt)
        assert (husky/'post-commit').exists() and not touched.exists()
        (alt/'a.ts').write_text('export function retainedOther(){return 2}\n')
        git('add','a.ts',where=alt);p=git('commit','-qm','custom hook refresh',where=alt)
        assert 'Codeweave refresh failed' not in p.stderr
        with closing(connect(otherdb,True)) as c:
            assert 'retainedOther' in c.execute("select source from file where path='a.ts'").fetchone()[0]
        # Same physical archive, another explicit publication changes its checkout
        # authority; old hooks must not re-bind it after another Git event.
        peer=t/'peer';peer.mkdir();(peer/'p.ts').write_text('export function peerRepo(){return 7}\n')
        call('index',peer,archive=otherdb,where=peer)
        stable=rev(otherdb)
        (alt/'a.ts').write_text('export function unauthorizedHook(){return 1}\n')
        git('add','a.ts',where=alt);p=git('commit','-qm','unbound hook',where=alt)
        assert 'Codeweave refresh failed' in p.stderr and rev(otherdb)==stable
        assert 'peerRepo' in names('peerRepo',otherdb) and 'unauthorizedHook' not in names('unauthorizedHook',otherdb)
        hook('remove','--apply','--hook','post-commit',archive=otherdb,where=alt)
        assert not (husky/'post-commit').exists()
        result['actual_custom_local_husky_explicit_retention_and_stale_binding']=True
    assert hashlib.file_digest(cli.open('rb'),'sha256').hexdigest()==digest
    return {'binary_sha256':digest,'driver_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),'observations':result}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--cli',required=True,type=Path);p.add_argument('--out',required=True,type=Path);a=p.parse_args()
    d=measure(a.cli);a.out.write_text(json.dumps(d,indent=2)+'\n');print(json.dumps(d))
