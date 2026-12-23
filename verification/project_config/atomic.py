"""Prove the old reader, new reader and subsequent repair against the very same archive."""
import argparse,hashlib,json,sqlite3,subprocess,tempfile
from pathlib import Path
def run(cli,expect_old=False):
    with tempfile.TemporaryDirectory() as tmp:
        tmp=Path(tmp);p=tmp/'repo';p.mkdir();db=tmp/'index.sqlite';f=p/'a.ts'
        def cmd(*args,ok):
            q=subprocess.run([cli,'--db',db,'--repo','one',*args],capture_output=True,timeout=30)
            assert (q.returncode==0)==ok,(q.returncode,q.stderr.decode()[-1500:])
            return q
        def state(cx):
            return [cx.execute('select revision from repo where id=?',('one',)).fetchone(),
                    cx.execute('select name from node where repo=? order by name',('one',)).fetchall(),
                    cx.execute('select data from provenance where repo=?',('one',)).fetchone()]
        records={}
        def token(cx):
            row=state(cx)
            v=json.loads(row[2][0]) if row[2] else None
            return dict(revision=row[0][0],symbols=[x[0] for x in row[1]],provenance=v and {k:v.get(k) for k in ('origin','immutable','gitState')},checkout_binding=bool(v and '_localCliRoot' in v))
        f.write_text('export function firstRevision(){return 1}\n')
        cmd('index',p,ok=True)
        archive=(db.stat().st_dev,db.stat().st_ino)
        with sqlite3.connect(db,isolation_level=None) as external,sqlite3.connect(db,isolation_level=None) as held:
            external.execute("create trigger fail_end before insert on provenance begin select raise(abort,'test publication fault'); end")
            held.execute('begin');old=state(held)
            assert ('firstRevision',) in old[1] and old[2]
            f.write_text('export function secondRevision(){return 2}\n')
            q=cmd('index',p,ok=False)
            assert b'test publication fault' in q.stderr
            assert state(held)==old
            records["worktree"]={"pinnedAfterError":token(held),"freshAfterError":token(external)}
            after=state(external);partial=after!=old
            if expect_old:
                assert partial and ('secondRevision',) in after[1] and after[2] is None
            else:
                assert not partial, 'failed terminal provenance write published a different graph or provenance'
            external.execute('drop trigger fail_end')
            cmd('index',p,ok=True);fixed=state(external)
            assert fixed[0]!=old[0] and fixed[2] and ('secondRevision',) in fixed[1] and ('firstRevision',) not in fixed[1]
            records["worktree"]["freshAfterRetry"]=token(external)
            assert state(held)==old
            held.execute('commit');assert state(held)==fixed
            external.execute('begin immediate')
            f.write_text('export function thirdRevision(){return 3}\n')
            q=cmd('index',p,ok=False)
            assert b'locked' in q.stderr.lower() or b'busy' in q.stderr.lower()
            assert state(held)==fixed;external.execute('rollback')
            cmd('index',p,ok=True);assert ('thirdRevision',) in state(held)[1]
        # Same real SQL fault in immutable materialization. A temp export must not
        # gain the ability to read a later live checkout by digest.
        def git(*args):
            return subprocess.check_output(['git','-C',p,'-c','user.name=fixture','-c','user.email=test@invalid','-c','core.hooksPath=/dev/null','-c','commit.gpgsign=false',*args],stderr=subprocess.PIPE,timeout=15).decode().strip()
        git('init','-q');git('add','a.ts');git('commit','-qm','first');c1=git('rev-parse','HEAD')
        cmd('index-commit',p,'--commit',c1,ok=True)
        f.write_text('export function immutableFour(){return 4}\n');git('add','a.ts');git('commit','-qm','next');c2=git('rev-parse','HEAD')
        with sqlite3.connect(db,isolation_level=None) as external,sqlite3.connect(db,isolation_level=None) as held:
            external.execute("create trigger fail_end before insert on provenance begin select raise(abort,'test publication fault'); end")
            held.execute('begin');old=state(held);assert json.loads(old[2][0])['commit']==c1
            q=cmd('index-commit',p,'--commit',c2,ok=False);assert b'test publication fault' in q.stderr
            records["gitObject"]={"pinnedAfterError":token(held),"freshAfterError":token(external)}
            after=state(external);immutable_partial=after!=old
            assert immutable_partial==expect_old and state(held)==old
            if expect_old: assert after[2] is None and ('immutableFour',) in after[1]
            external.execute('drop trigger fail_end');cmd('index-commit',p,'--commit',c2,ok=True)
            fixed=state(external);v=json.loads(fixed[2][0])
            assert fixed[0]!=old[0] and v['immutable'] and v['commit']==c2 and '_localCliRoot' not in v and ('immutableFour',) in fixed[1]
            records["gitObject"]["freshAfterRetry"]=token(external)
            assert state(held)==old;held.execute('commit');assert state(held)==fixed
        assert archive==(db.stat().st_dev,db.stat().st_ino)
        return dict(observed=records,same_archive_inode=True,binary_sha256=hashlib.sha256(cli.read_bytes()).hexdigest(),real_trigger_raised=True,partial_publication=partial,immutable_partial_publication=immutable_partial,immutable_has_no_checkout_authority=True,old_reader_stays_pinned=True,successful_retry_and_reuse=True,separate_writer_busy_and_release=True)
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('--cli',type=Path,required=True);a.add_argument('--out',type=Path,required=True);a.add_argument('--expect-old-defect',action='store_true');opt=a.parse_args();v=run(opt.cli.resolve(),opt.expect_old_defect);opt.out.write_text(json.dumps(v,indent=2)+'\n');print(v)
