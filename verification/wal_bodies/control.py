#!/usr/bin/env python3
"""Crash a local writer after COMMIT and during a new transaction. Never targets an existing user archive."""
import argparse,hashlib,json,os,selectors,signal,sqlite3,subprocess,sys,tempfile
from pathlib import Path
def need(v,why):
    if not v:raise RuntimeError(why)
def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
WRITER=r"""
import sqlite3,sys,time
c=sqlite3.connect(sys.argv[1],isolation_level=None)
c.execute("pragma journal_mode=WAL");c.execute("pragma wal_autocheckpoint=0")
c.execute("create table if not exists wal_fixture(id integer primary key, marker text, bytes blob)")
c.execute('begin')
for i in range(8):c.execute("insert into wal_fixture values (?, ?, zeroblob(262144))",(i,'committed'))
c.execute('commit');c.execute('begin')
for i in range(8,24):c.execute("insert into wal_fixture values (?, ?, zeroblob(262144))",(i,'pending'))
print("ready",flush=True);time.sleep(30)
"""
def crash(db):
    p=subprocess.Popen([sys.executable,'-c',WRITER,db],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
    try:
        with selectors.DefaultSelector() as sel:
            sel.register(p.stdout,selectors.EVENT_READ)
            need(sel.select(10) and p.stdout.readline().strip()=="ready","crash fixture did not reach mixed commit state")
        p.kill();need(p.wait(5)==-signal.SIGKILL,"fixture did not stop via SIGKILL")
    finally:
        if p.poll() is None:p.kill();p.wait(5)
def run(cli):
    env={**os.environ,'SPANNERCG_WAL_HEAL_MB':'1'}
    with tempfile.TemporaryDirectory() as work:
        d=Path(work);g=d/'graph';wal=d/'graph-wal';repo=d/'source';repo.mkdir();src='def retained_payload():\n    return 17\n';(repo/'a.py').write_text(src)
        def command(*args):return json.loads(subprocess.check_output([cli,'--db',g,'--repo','scope',*args],env=env,timeout=10))
        rev=command('index',repo,'--store-source')['revision']
        crash(g);before=digest(wal);old_size=wal.stat().st_size;need(old_size>1024*1024,"no oversize WAL")
        # No RW connection exists after SIGKILL. A read-only reopen+close must not fold the WAL.
        need(command('archive-info')['journalMode']=='wal',"wrong mode")
        read=command('node','--file','a.py');need(read['revision']==rev and 'retained_payload' in read['code']['text'],"wrong archival snapshot")
        need(digest(wal)==before and old_size==wal.stat().st_size,"reader truncated or modified WAL")
        hold=sqlite3.connect(g.as_uri()+'?mode=ro',uri=True,isolation_level=None)
        try:
            expected=[('committed',8)]
            need(hold.execute('select marker,count(*) from wal_fixture group by marker').fetchall()==expected,"uncommitted data visible")
            # Leave hold open, but do not pin any active transaction. Clean last-close
            # behavior cannot pass this control in place of maintenance at writer open.
            command('setup');need(wal.exists() and wal.stat().st_size<old_size,"no actual writer-open recovery")
            need(hold.execute('select marker,count(*) from wal_fixture group by marker').fetchall()==expected,"bad crash recovery")
            need(command('node','--file','a.py')['code']==read['code'] and command('status')['revision']==rev,"altered source or revision")
        finally:hold.close()
        f=d/'foreign';crash(f);fw=d/'foreign-wal';foreign=(digest(f),digest(fw))
        p=subprocess.run([cli,'--db',f,'setup'],env=env,capture_output=True,timeout=10)
        need(p.returncode and b'not a code graph database' in p.stderr,"foreign archive accepted")
        need((digest(f),digest(fw))==foreign,"rejecting foreign archive changed its main DB or WAL")
        return {"cli_sha256":digest(cli),"signals":["SIGKILL","SIGKILL"],"threshold_bytes":1048576,
            "read_only_archive_and_node_lifetime_wal_bytes_unchanged":True,
            "writer_reclaims_wal_while_another_idle_connection_remains":True,
            "committed_rows":8,"uncommitted_rows_visible":0,"retained_source_and_revision_intact":True,"foreign_main_and_wal_bytes_unchanged":True}
if __name__=="__main__":
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('--cli',type=Path,required=True);a.add_argument('--out',type=Path,required=True);p=a.parse_args()
    x=run(p.cli.resolve());p.out.write_text(json.dumps(x,indent=2)+'\n');print(json.dumps(x))
