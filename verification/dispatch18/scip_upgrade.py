"""Old → same source/artifact → no-op → fresh. Never count this post-pin probe as original coverage."""
import hashlib,json,os,shutil,sqlite3,subprocess,sys,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def measure(old,new):
    binaries=[sha(x) for x in (old,new)]
    f=HERE/'fixture';artifact=f/'graph.scip'
    def cmd(exe,db,*args):
        env={**os.environ}
        if exe==old:env['LLVM_PROFILE_FILE']=os.devnull
        return json.loads(subprocess.check_output([exe,'--repo','r','--db',db,*args],env=env,timeout=60))
    def rows(db):
        with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
            return {t:c.execute('select '+fields+' from '+t+' order by '+fields).fetchall()for t,fields in [('node','id,name,path,start_line,scip'),('ref','src,kind,line,col,scip'),('edge','src,dst,kind,line,col,provenance')]}
    def directs(exe,db):
        out={}
        for caller in ['from_store','from_ledger','unicode_call','café']:
            r=cmd(exe,db,'callees',caller)
            ns={n['id']:n for n in r['nodes']}
            out[caller]=[(ns[e['to']['id']]['name'],ns[e['to']['id']]['startLine'],e['kind'],e['line'],e['column'],e['provenance']) for e in r['edges']if e['from']==r['root'] or (e['from']['id']==r['root']['id'] and e['from']['repo']=='r')]
        return out
    with tempfile.TemporaryDirectory() as d:
        d=Path(d);pr=d/'crate';pr.mkdir()
        for p in ['Cargo.toml','Cargo.lock','src/lib.rs']:
            dest=pr/p;dest.parent.mkdir(exist_ok=True);shutil.copyfile(f/p,dest)
        warm=d/'warm.db';fresh=d/'fresh.db'
        a=cmd(old,warm,'index',pr,'--scip',artifact);oldrows=rows(warm);before=directs(old,warm)
        assert a['published'] and all(scip is None for _,name,_,_,scip in oldrows['node'] if name=='put')
        assert not before['from_store'] and not before['from_ledger'],before
        b=cmd(new,warm,'sync',pr,'--scip',artifact);z=rows(warm);newcalls=directs(new,warm)
        assert b['published'] and b['revision']!=a['revision'] and not b['sourceChanges']['modified'],(a,b)
        c=cmd(new,warm,'sync',pr,'--scip',artifact)
        e=cmd(new,fresh,'index',pr,'--scip',artifact)
        assert not c['published'] and e['published'] and c['revision']==b['revision']==e['revision'] and rows(warm)==z==rows(fresh) and directs(new,fresh)==newcalls
        assert newcalls['from_store']==[('put',5,'calls',14,39,'scip')] and newcalls['from_ledger']==[('put',8,'calls',15,41,'scip')],newcalls
        # The calling *syntax* classifier may represent raw/UTF8 names as references;
        # independently require exact producer identity / endpoint and do not widen role.
        for caller,wanted,ln in [('unicode_call','café',25),('café','r#type',24)]:
            assert len(newcalls[caller])==1 and newcalls[caller][0][:2]==(wanted,ln) and newcalls[caller][0][5]=='scip',newcalls
        actual={line:s for _,name,_,line,s in z['node']if name in ('put','r#type','café')}
        prefix='rust-analyzer cargo qualified_receiver 0.1.0 '
        wanted={5:'impl#[Store]put().',8:'impl#[Ledger]put().',24:'impl#[Store]`r#type`().',25:'impl#[Store]`café`().'}
        assert actual=={k:prefix+w for k,w in wanted.items()}
        assert all(v.encode() in artifact.read_bytes() for v in actual.values())
        assert binaries==[sha(x) for x in (old,new)]
        return dict(previous_cli_sha256=binaries[0],current_cli_sha256=binaries[1],script_sha256=sha(__file__),fixture_sha256={str(p.relative_to(f)):sha(p)for p in (f/'graph.scip',f/'Cargo.toml',f/'Cargo.lock',f/'src/lib.rs')},old_stats=a['scip'],current_stats=b['scip'],old_revision=a['revision'],current_revision=b['revision'],old_calls=before,current_calls=newcalls,exact_producer_ids=actual,no_op_published=c['published'],fresh_equals_warm_all_safe_rows=True,same_source_and_artifact=True,scope='post-pin local Rust fixture; graph relationship not a claim that the methods ran during indexing. Upstream denominator unchanged.')
if __name__=='__main__':
    old,new,out=map(lambda s:Path(s).resolve(),sys.argv[1:]);data=measure(old,new);out.write_text(json.dumps(data,indent=2,ensure_ascii=False)+'\n');print(data['current_calls'])
