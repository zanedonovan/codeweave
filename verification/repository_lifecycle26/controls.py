"""Real owner-scoped archives: create/clear, old held reader, kill-before-commit, and scan evidence."""
import argparse,hashlib,json,os,sqlite3,subprocess,tempfile,time
from pathlib import Path
def run(binary):
 binary=binary.resolve();digest=hashlib.sha256(binary.read_bytes()).hexdigest()
 results={}
 with tempfile.TemporaryDirectory(prefix='cw26-lifecycle-') as root:
    root=Path(root);checkout=root/'checkout';checkout.mkdir()
    peer=root/'peer';peer.mkdir()
    env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_','GIT_'))}
    home=root/'home';home.mkdir()
    env.update(HOME=str(home),XDG_CONFIG_HOME=str(home),XDG_CACHE_HOME=str(home/'cache'),GIT_CONFIG_GLOBAL=os.devnull,GIT_CONFIG_NOSYSTEM='1')
    db=root/'archive'
    def argv(*args,archive=db):return [str(binary),'--db',str(archive),*(str(x) for x in args)]
    def cmd(*args,archive=db,ok=True):
        p=subprocess.run(argv(*args,archive=archive),cwd=checkout,env=env,capture_output=True,text=True,timeout=30)
        if ok: assert p.returncode==0,(args,p.stderr);return json.loads(p.stdout)
        assert p.returncode!=0,(args,p.stdout);return p.stderr
    def status(repo='r',archive=db): return cmd('--repo',repo,'status',archive=archive)
    def rows(c,sql,args=()):return c.execute(sql,args).fetchall()
    def physical(c,repo='r'):
        d={}
        for name in ('repo','file','node','edge','ref','raw_cache','provenance','text_map','publication_scan','derivation_evidence','qualified_call_publication','virtual_site','contract_site','redux_dispatch_site'):
            if rows(c,'select 1 from sqlite_schema where type=\'table\' and name=?',(name,)):
                d[name]=rows(c,'select * from '+name+' where '+('id' if name=='repo' else 'repo')+'=?',(repo,))
        return d
    assert cmd('status')['initialized'] is False
    assert not db.exists()
    cmd('clear-repo','r','--yes','--at-revision','missing',ok=False)
    assert not db.exists()
    cmd('setup')
    assert cmd('repos')['repos']==[]
    cmd('--repo','r','status',ok=False)
    cmd('--repo','r','query','x',ok=False)
    first=cmd('setup','--create-repo','r')['revision']
    assert first.startswith('cg-unindexed:v1:')
    assert status()['lastIndexed'] is None and status()['index']=={'state':'unindexed','scan':None}
    assert status()['counts']['files']==0
    assert cmd('--repo','r','query','x')['nodes']==[]
    cmd('--repo','r','query','-p',str(checkout),'x',ok=False)
    cmd('setup','--create-repo','r',ok=False)
    assert status()['revision']==first
    results['known_empty_unknown_and_duplicate']=True
    (checkout/'a.ts').write_text('export function main(){ return 7; }\n')
    (checkout/'binary.ts').write_bytes(b'\x00\x01\x02')
    (checkout/'big.ts').write_text('x'*(4*1024*1024+1))
    (checkout/'unsupported.extension26').write_text('not indexed')
    published=cmd('--repo','r','index',checkout,'--store-source')
    assert published['published'] is True and published['revision']!=first
    s=status();scan=published['publicationScan']
    assert s['index']['scan']==scan and s['index']['state']=='partial'
    assert scan['indexed']==s['counts']['files']==1
    assert scan['skippedBinary']==scan['skippedOversized']==1
    assert scan['skippedUnsupported']>=1
    assert scan['consideredByPolicy']==sum(scan[n] for n in ('indexed','skippedUnsupported','skippedOversized','skippedBinary'))
    assert isinstance(s['lastIndexed'],str)
    results['actual_policy_scan']=scan
    (peer/'other.ts').write_text('export function other(){return 9;}\n')
    cmd('setup','--create-repo','peer')
    cmd('--repo','peer','index',peer)
    old=sqlite3.connect('file:'+str(db)+'?mode=ro',uri=True);old.execute('BEGIN')
    before=physical(old);sibling=physical(old,'peer')
    assert len(before['file'])==1 and before['file'][0][4] is not None
    with sqlite3.connect(db) as lock:
        lock.execute('BEGIN IMMEDIATE')
        (checkout/'a.ts').write_text('export function revised(){ return 8; }\n')
        p=subprocess.Popen(argv('--repo','r','sync',checkout,'--store-source'),cwd=checkout,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        try:
            end=time.monotonic()+3
            while time.monotonic()<end:
                assert p.poll() is None
                if cmd('writer-status')['writerActive']:break
                time.sleep(.02)
            else:raise AssertionError('no live writer lease before blocked transaction')
            assert p.poll() is None
            p.kill()
            p.communicate(timeout=10)
        finally:
            if p.poll() is None:p.kill();p.communicate(timeout=10)
            lock.rollback()
        assert p.returncode==-9
    assert not cmd('writer-status')['writerActive']
    with sqlite3.connect('file:'+str(db)+'?mode=ro',uri=True) as fresh:
        assert physical(fresh)==before
        assert physical(fresh,'peer')==sibling
    assert status()['index']['scan']==scan
    assert physical(old)==before
    results['real_blocked_writer_killed_before_commit']=True
    repaired=cmd('--repo','r','sync',checkout,'--store-source')
    assert repaired['published'] and repaired['revision']!=published['revision']
    assert cmd('--repo','r','query','revised')['nodes']
    assert physical(old)==before
    now=status();rev=now['revision']
    cmd('clear-repo','r','--yes','--at-revision',published['revision'],ok=False)
    cmd('clear-repo','r','--at-revision',rev,ok=False)
    assert status()['revision']==rev
    with sqlite3.connect(db) as fault:
        fault.execute("CREATE TRIGGER reject_clear BEFORE INSERT ON repo WHEN NEW.id='r' AND NEW.revision LIKE 'cg-unindexed:%' BEGIN SELECT RAISE(ABORT,'controlled fault'); END;")
        baseline=physical(fault)
        cmd('clear-repo','r','--yes','--at-revision',rev,ok=False)
        assert physical(fault)==baseline
        fault.execute('DROP TRIGGER reject_clear')
    cleared=cmd('clear-repo','r','--yes','--at-revision',rev)
    assert cleared['revision'] not in (first,rev)
    assert status()['lastIndexed'] is None and status()['index']['state']=='unindexed'
    assert cmd('--repo','r','query','revised')['nodes']==[]
    assert physical(old)==before and physical(old,'peer')==sibling
    old.rollback();old.close()
    with sqlite3.connect('file:'+str(db)+'?mode=ro',uri=True) as fresh:
        assert physical(fresh,'peer')==sibling
        assert all(not v for k,v in physical(fresh).items() if k!='repo')
    results['real_clear_cas_fault_old_reader_scope_and_source_removal']=True
    result=cmd('--repo','r','index',checkout,'--store-source');fresh_db=root/'fresh'
    rebuilt=cmd('--repo','r','index',checkout,'--store-source',archive=fresh_db)
    assert result['revision']==rebuilt['revision']
    assert status()['index']['scan']==status(archive=fresh_db)['index']['scan']
    assert cmd('--repo','r','query','revised')['nodes']==cmd('--repo','r','query','revised',archive=fresh_db)['nodes']
    # Unchanged full scan measures this attempt and does not change the durable receipt.
    noop=cmd('--repo','r','sync',checkout,'--store-source')
    assert not noop['published'] and noop['publicationScan']==status()['index']['scan']
    results['cleared_reindexed_warm_fresh_equal']=True
    persisted=status()['index']['scan']
    (checkout/'another.unknown26').write_text('new unsupported file, same graph')
    observed=cmd('--repo','r','sync',checkout,'--store-source')
    assert not observed['published'] and observed['revision']==result['revision']
    assert observed['publicationScan']['skippedUnsupported']==persisted['skippedUnsupported']+1
    assert status()['index']['scan']==persisted
    results['no_op_scan_attempt_does_not_replace_durable_receipt']=True
 return {'binary_sha256':digest,'script_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),'observations':results}
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--cli',required=True,type=Path);p.add_argument('--out',required=True,type=Path);a=p.parse_args()
 d=run(a.cli);a.out.write_text(json.dumps(d,indent=2)+'\n');print(json.dumps(d))
