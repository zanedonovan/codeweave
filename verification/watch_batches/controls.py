#!/usr/bin/env python3
"""Linux inotify and real SQLite writers. No synthetic path events or callback mock."""
import argparse, contextlib, hashlib, json, os, shutil, signal, sqlite3, subprocess, sys, tempfile, time
from pathlib import Path

def sha(path):
    with open(path,'rb') as f: return hashlib.file_digest(f,'sha256').hexdigest()
def write(path,name):
    path.write_text('export function '+name+'() { return 1; }\n')
def wait(predicate, label, timeout=9):
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        result=predicate()
        if result:return result
        time.sleep(.045)
    raise AssertionError('timeout: '+label)

def generation(connection):
    # All fields are from the same authorized temporary repo. Include exact file
    # hashes/semantic records + timestamp so a partial replacement cannot hide.
    statements=[
        "select id,revision,indexed_at from repo where id='batch'",
        "select path,data from file where repo='batch' order by path",
        "select id,data from node where repo='batch' order by id",
        "select src,dst,kind,line,col,provenance from edge where repo='batch' order by 1,2,3,4,5,6",
        "select data from provenance where repo='batch'"]
    rows=[list(connection.execute(q)) for q in statements]
    assert len(rows[0])==len(rows[-1])==1 and rows[1] and rows[2]
    return hashlib.sha256(json.dumps(rows,ensure_ascii=False,separators=(',',':')).encode()).hexdigest()

class Watch:
    def __init__(self,cli,area):
        self.root=area/'checkout';self.root.mkdir()
        self.db=area/'graph.sqlite';self.log=area/'log';self.cli=cli;self.proc=None
        self.argv=[str(cli),'--db',str(self.db),'--repo','batch']
    def cmd(self,*args):
        return json.loads(subprocess.check_output([*self.argv,*args],timeout=7))
    def names(self):
        return {(v['filePath'],v['name']) for v in self.cmd('query','Marker','--limit','60')['nodes']}
    def has(self,p,n):return (p,n) in self.names()
    @contextlib.contextmanager
    def running(self,period=3600):
        with self.log.open('w') as stream:
            self.proc=subprocess.Popen([*self.argv,'watch',str(self.root),'--debounce-ms','35','--reconcile-secs',str(period)],
                stdout=subprocess.DEVNULL,stderr=stream,env={**os.environ,'SPANNERCG_NO_WATCH':'0'})
            try:
                def alive():
                    if self.proc.poll() is not None:raise AssertionError(self.log.read_text())
                    return 'watch ready' in self.log.read_text()
                wait(alive,'watch readiness');yield self
            except Exception:
                print(self.log.read_text()[-4000:],file=sys.stderr);raise
            finally:
                if self.proc.poll() is None:self.proc.send_signal(signal.SIGTERM)
                try:code=self.proc.wait(timeout=10)
                except subprocess.TimeoutExpired:self.proc.kill();self.proc.wait();raise
                if code:raise AssertionError(self.log.read_text()[-1200:])
        assert self.cmd('writer-status')['writerActive'] is False
    def with_log(self,word):return word in self.log.read_text()

def controls(binary):
    if sys.platform!='linux':raise RuntimeError('requires actual Linux inotify + POSIX hardlinks')
    result={'platform':sys.platform,'control_sha256':sha(__file__)}
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);cli=base/'codeweave';shutil.copy2(binary,cli);result['cli_sha256']=sha(cli)
        area=base/'scoped';area.mkdir();w=Watch(cli,area)
        changed=w.root/'a.ts';side=w.root/'b.ts';child=w.root/'nested';child.mkdir()
        write(changed,'MarkerOld');write(side,'MarkerOutsideOld');write(child/'c.ts','MarkerChild')
        alias=area/'external-link.ts';os.link(side,alias)
        with w.running():
            expected={('a.ts','MarkerOld'),('b.ts','MarkerOutsideOld'),('nested/c.ts','MarkerChild')}
            assert expected<=w.names()
            # This host's outside-link write is invisible to its directory subscription.
            write(alias,'MarkerOutsideNew')
            alt=area/'counterfactual.sqlite';args=[str(cli),'--db',str(alt),'--repo','independent']
            subprocess.run([*args,'index',str(w.root)],check=True,capture_output=True,timeout=10)
            separate=json.loads(subprocess.check_output([*args,'query','MarkerOutsideNew']))
            assert any(n['filePath']=='b.ts' and n['name']=='MarkerOutsideNew' for n in separate['nodes'])
            time.sleep(.4);assert expected<=w.names() and w.log.read_text().count('watch published')==1
            write(changed,'MarkerScoped')
            wait(lambda:w.has('a.ts','MarkerScoped'),'selected publication')
            assert w.with_log('mode=scoped') and w.has('b.ts','MarkerOutsideOld') and not w.has('b.ts','MarkerOutsideNew')
            # Removing the directory invalidates the narrow profile; only a real full can
            # recover the unseen content edit AND remove records below the old directory.
            shutil.rmtree(child)
            wait(lambda:w.has('b.ts','MarkerOutsideNew') and not w.has('nested/c.ts','MarkerChild'),'full fallback')
            assert w.with_log('mode=full') and not w.has('b.ts','MarkerOutsideOld')
            mode_scoped=True
            before=w.cmd('status')['revision']
            lock=sqlite3.connect(w.db,timeout=2)
            try:
                lock.execute('BEGIN IMMEDIATE');write(changed,'MarkerAfterLock')
                wait(lambda:w.with_log('watch busy; previous revision retained'),'actual SQLite busy + scheduled retry',15)
                assert w.cmd('status')['revision']==before and w.has('a.ts','MarkerScoped') and not w.has('a.ts','MarkerAfterLock')
            finally: lock.rollback();lock.close()
            wait(lambda:w.has('a.ts','MarkerAfterLock'),'released lock retry')
            assert w.cmd('status')['revision']!=before
            # The fault is in the LAST write of a non-scoped publication. If the
            # graph commits separately from checkout provenance, the new symbol leaks.
            previous=w.cmd('status')['revision']
            read_only=w.db.resolve().as_uri()+'?mode=ro'
            with contextlib.closing(sqlite3.connect(read_only,uri=True)) as pinned:
                pinned.execute('BEGIN');before_graph=generation(pinned)
                with sqlite3.connect(w.db) as audit:
                    audit.execute("CREATE TRIGGER reject_test_origin BEFORE INSERT ON provenance WHEN NEW.repo='batch' BEGIN SELECT RAISE(ABORT,'verified-test-origin-refusal'); END")
                marker=w.root/'full.py';marker.write_text('def MarkerAtomicOrigin(): pass\n')
                wait(lambda:w.with_log('verified-test-origin-refusal'),'actual provenance failure after graph inserts')
                assert w.cmd('status')['revision']==previous and not w.has('full.py','MarkerAtomicOrigin'), 'failed final provenance write leaked a new graph'
                with contextlib.closing(sqlite3.connect(read_only,uri=True)) as fresh:
                    fresh.execute('BEGIN');assert generation(fresh)==generation(pinned)==before_graph
                with sqlite3.connect(w.db) as audit:audit.execute('DROP TRIGGER reject_test_origin')
                wait(lambda:w.has('full.py','MarkerAtomicOrigin'),'full publication after final write recovered')
                assert generation(pinned)==before_graph and w.cmd('status')['revision']!=previous
                with contextlib.closing(sqlite3.connect(read_only,uri=True)) as fresh:
                    fresh.execute('BEGIN');after_graph=generation(fresh)
                    assert after_graph!=before_graph
                result.update(before_atomic_generation_sha256=before_graph,after_repair_generation_sha256=after_graph,
                              old_reader_survives_retry=True,same_file_hashes_and_graph_for_new_reader_during_rollback=True)
            # Replacing the source directory must not import files from the new root.
            saved=area/'old-checkout';w.root.rename(saved);w.root.mkdir();write(w.root/'x.ts','MarkerWrongRoot')
            wait(lambda:w.with_log('checkout directory identity changed'),'refusal of replacement before publication')
            assert w.has('a.ts','MarkerAfterLock') and not w.has('x.ts','MarkerWrongRoot')
        # Explicit restart binds the newly selected checkout and performs initial full scan.
        with w.running():
            assert w.has('x.ts','MarkerWrongRoot') and not w.has('a.ts','MarkerAfterLock')
        result.update(native_scoped_not_hidden_full=mode_scoped,dir_removal_full_incorporates_unobserved_edit=True,
                      independent_full_counterfactual=True,failed_final_provenance_write_rolls_back_graph=True,sqlite_busy_retains_prior_graph=True,release_retries_without_periodic=True,
                      root_replacement_rejected=True,explicit_restart_rebinds=True,lease_released=True)
        area=base/'degraded';area.mkdir();w=Watch(cli,area)
        config=w.root/'spannercg.json';config.write_text('{}\n');alias=area/'repair';os.link(config,alias)
        src=w.root/'main.ts';write(src,'MarkerDegradedBefore')
        with w.running(period=2):
            assert w.has('main.ts','MarkerDegradedBefore')
            config.write_text('{"include": [\n');write(src,'MarkerDegradedAfter')
            wait(lambda:w.with_log('watch degraded; full repair pending'),'six failed publications and retained repair')
            assert w.cmd('writer-status')['writerActive'] is True and w.has('main.ts','MarkerDegradedBefore') and not w.has('main.ts','MarkerDegradedAfter')
            alias.write_text('{}\n')
            wait(lambda:w.has('main.ts','MarkerDegradedAfter') and w.with_log('watch recovered'),'backoff recovery without a new in-tree wake',8)
        result.update(persistent_invalid_config_enters_degraded=True,previous_graph_queryable_while_degraded=True,
                      unseen_repair_recovers_without_restart=True,degraded_reconcile_seconds=2,scoped_reconcile_seconds=3600)
    return result
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--cli',type=Path,required=True);p.add_argument('--out',type=Path,required=True)
    opt=p.parse_args();d=controls(opt.cli.resolve());opt.out.write_text(json.dumps(d,indent=2)+'\n');print(json.dumps(d))
