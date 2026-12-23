"""Actual local publication, repair and watcher operations, only disposable archives."""
import argparse,hashlib,json,os,signal,sqlite3,subprocess,tempfile,time
from pathlib import Path
def run(cli):
 checks=[]
 def ok(name,cond):
    if not cond: raise AssertionError(name)
    checks.append(name)
 def call(argv,fail=False):
    p=subprocess.run([cli,*map(str,argv)],capture_output=True,timeout=25)
    if fail:
        assert p.returncode!=0,argv
        return (p.stdout+p.stderr).decode()
    assert p.returncode==0,(argv,p.stderr.decode()[-1500:])
    return json.loads(p.stdout)
 with tempfile.TemporaryDirectory() as work:
    base=Path(work);root=base/'project';root.mkdir();peer=base/'peer';peer.mkdir()
    f=root/'a.ts';f.write_text('export function alpha(){return 1}\n')
    (peer/'other.ts').write_text('export function separate(){return 2}\n')
    db=base/'graph';fresh=base/'fresh'
    def index(path=db,repo='r',checkout=root,op='index',deferred=False):
        return call(['--db',path,'--repo',repo,op,checkout]+(['--defer-wal']if deferred else []))
    a=index();other=index(repo='peer',checkout=peer)
    pin=sqlite3.connect(db);pin.execute('BEGIN')
    read=lambda c:c.execute('select id,revision from repo order by id').fetchall()
    facts=lambda c:c.execute('select id,path,name,kind,start_line,end_line from node where repo=\'r\' order by id').fetchall()
    old=read(pin);old_facts=facts(pin);f.write_text('export function beta(){return 2}\n')
    b=index(op='sync',deferred=True);c=index(fresh,deferred=False)
    ok('deferred_revision_equals_independent_default',b['revision']==c['revision'] and b['revision']!=a['revision'] and 'walMaintenance' in b and 'walMaintenance' not in c)
    with sqlite3.connect(fresh)as q,sqlite3.connect(db)as h:
        ok('schema_graph_equal_and_old_reader_unchanged',facts(q)==facts(h) and facts(pin)==old_facts and read(pin)==old)
    same=index(op='sync',deferred=True)
    ok('no_change_after_opt_in',same['revision']==b['revision'] and not same['published'])
    with sqlite3.connect(db)as w:
        w.execute("CREATE TRIGGER test_fail BEFORE INSERT ON repo WHEN NEW.id='r' BEGIN SELECT RAISE(ABORT,'controlled-fault'); END");w.commit()
        previous=read(w);prior=facts(w)
        f.write_text('export function final(){return 3}\n')
        error=call(['--db',db,'--repo','r','sync',root,'--defer-wal'],fail=True)
        ok('deferred_failed_publication_atomic','controlled-fault'in error and read(w)==previous and facts(w)==prior and read(pin)==old)
        w.execute('DROP TRIGGER test_fail');w.commit()
        final=index(op='sync',deferred=True);after=read(w)
        ok('retry_changes_only_selected_repo',after==[('peer',other['revision']),('r',final['revision'])] and read(pin)==old)
    pin.close()
    # Explicit, canonical repair: preserve rows and invalid peers.
    w=sqlite3.connect(db);before=facts(w);rv=read(w)
    w.executescript('DROP INDEX node_name;DROP INDEX edge_in;CREATE INDEX edge_in ON edge(repo,src,kind);')
    names=lambda:set(r[0]for r in w.execute("select name from sqlite_schema where type='index'"))
    corrupt=names();call(['--db',db,'repair-indexes','--yes'],True)
    ok('incorrect_index_never_overwritten',names()==corrupt and facts(w)==before and read(w)==rv)
    w.execute('DROP INDEX edge_in');w.commit()
    call(['--db',db,'repair-indexes'],True);ok('repair_requires_explicit_confirmation','node_name'not in names()and'edge_in'not in names())
    reader=sqlite3.connect(db);reader.execute('BEGIN');rr=read(reader)
    x=call(['--db',db,'repair-indexes','--yes'])
    ok('known_index_created_without_graph_change',set(x['repaired'])=={'node_name','edge_in'}and {'node_name','edge_in'}<=names() and facts(w)==before and read(w)==rv==rr==read(reader))
    reader.close()
    ok('repeated_repair_noop',call(['--db',db,'repair-indexes','--yes'])=={'repaired':[]})
    w.close()
    absent=base/'absent';call(['--db',absent,'repair-indexes','--yes'],True)
    ok('absent_archive_and_locked_name_not_created',not absent.exists()and not Path(str(absent)+'.writer.lock').exists())
    foreign=base/'foreign';with_foreign=sqlite3.connect(foreign);with_foreign.execute('CREATE TABLE unrelated(a)');with_foreign.close()
    digest=hashlib.sha256(foreign.read_bytes()).hexdigest();call(['--db',foreign,'repair-indexes','--yes'],True)
    ok('foreign_archive_unchanged',hashlib.sha256(foreign.read_bytes()).hexdigest()==digest and not Path(str(foreign)+'.writer.lock').exists())
    # Real notified writes; full periodic reconciliation cannot explain these within the deadline.
    def watch(setting,flag,wait_old):
        folder=base/('watch'+str(len(checks)));folder.mkdir();src=folder/'a.ts';src.write_text('export function before(){return 1}\n')
        archive=base/(folder.name+'.db');initial=index(archive,checkout=folder)
        env=dict(os.environ,SPANNERCG_NO_WATCH='0',SPANNERCG_WATCH_DEBOUNCE_MS=setting)
        log=base/(folder.name+'.log')
        cmd=[cli,'--db',archive,'--repo','r','watch',folder,'--reconcile-secs','3600']
        if flag is not None:cmd+=['--debounce-ms',str(flag)]
        with log.open('wb')as err:
            p=subprocess.Popen(cmd,stdout=subprocess.DEVNULL,stderr=err,env=env)
            def wait(predicate,seconds):
                end=time.monotonic()+seconds
                while time.monotonic()<end:
                    if p.poll()is not None:raise AssertionError(log.read_text()[-1400:])
                    if predicate():return True
                    time.sleep(.025)
                return False
            def revision():
                with sqlite3.connect(archive,timeout=.4)as conn:return conn.execute("select revision from repo where id='r'").fetchone()[0]
            try:
                assert wait(lambda:'watch ready' in log.read_text(),12)
                started_rev=revision()
                assert not any(n.get('name')=='after'for n in call(['--db',archive,'--repo','r','query','after'])['nodes'])
                src.write_text('export function after(){return 2}\n')
                if wait_old:
                    ok('long_debounce_keeps_old_revision_for_quiet_window',not wait(lambda:revision()!=started_rev,wait_old))
                assert wait(lambda:revision()!=started_rev,6)
                result=call(['--db',archive,'--repo','r','query','after'])
                ok('actual_notified_after_'+str(len(checks)),any(n['name']=='after'for n in result['nodes']))
            finally:
                if p.poll()is None:
                    p.send_signal(signal.SIGTERM)
                    try:p.wait(timeout=6)
                    except subprocess.TimeoutExpired:p.kill();p.wait();raise
            assert p.returncode==0
    watch('2000',None,.8)
    watch('60000',100,0)
    watch('not-a-number',None,0)
 return dict(binary_sha256=hashlib.sha256(cli.read_bytes()).hexdigest(),control_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),checks=checks)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--cli',type=Path,required=True);p.add_argument('--out',type=Path,required=True);a=p.parse_args()
 d=run(a.cli.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n');print(len(d['checks']),'passed')
