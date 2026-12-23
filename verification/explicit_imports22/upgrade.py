"""Public .63 archive → same source .64. Verify query coordinates and unchanged no-op."""
import hashlib,json,os,subprocess,sys,tempfile
from pathlib import Path
def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def measure(old,new):
    with tempfile.TemporaryDirectory() as td:
        w=Path(td);src=w/'repo';db=w/'previous.db';fresh=w/'fresh.db'
        files={'src/lib.rs':'pub mod inner;\n','src/inner.rs':'pub mod users;\nmod profiles;\npub fn real(){ users::router(); profiles::router(); }\n','src/inner/users.rs':'pub fn router() {}\n','src/inner/profiles.rs':'pub fn router() {}\n','noise/router.rs':'pub fn router(){}\n'}
        for p,s in files.items():
            f=src/p;f.parent.mkdir(parents=True,exist_ok=True);f.write_text(s)
        def run(binary,db,*cmd):
            e=os.environ.copy()
            if binary==old:e['LLVM_PROFILE_FILE']=os.devnull
            else:e.setdefault('LLVM_PROFILE_FILE',str(w/'%m-%p.profraw'))
            return json.loads(subprocess.check_output([binary,'--db',db,'--repo','r','--json',*cmd],env=e,text=True,timeout=60))
        def sites(binary,db):
            q=run(binary,db,'callees','real','--file','src/inner.rs');N={n['id']:n for n in q['nodes']}
            return sorted((N[e['to']['id']]['filePath'],e['line'],e['column']) for e in q['edges']if e['kind']=='calls' and N[e['to']['id']]['name']=='router')
        a=run(old,db,'index',src);before=sites(old,db);assert before==[],before
        b=run(new,db,'sync',src);after=sites(new,db)
        c=run(new,fresh,'index',src);fresh_pairs=sites(new,fresh)
        d=run(new,db,'sync',src)
        assert [x['published']for x in [a,b,c,d]]==[True,True,True,False]
        assert a['revision']!=b['revision']==c['revision']==d['revision']
        assert b['reused']==0 and b['extracted']==len(files) and d['extracted']==0 and d['reused']==len(files)
        assert not any(b['sourceChanges'][k] for k in ['added','removed','modified'])
        line=files['src/inner.rs'].splitlines()[2]
        assert after==fresh_pairs==sorted([('src/inner/users.rs',3,line.index('users::')),('src/inner/profiles.rs',3,line.index('profiles::'))])
        return dict(previous_sha256=digest(old),candidate_sha256=digest(new),driver_sha256=digest(Path(__file__)),files={f:digest(src/f)for f in sorted(files)},oldEdges=before,migratedEdges=after,freshEdges=fresh_pairs,states=[{k:x[k]for k in ['revision','published','reused','extracted']} for x in[a,b,c,d]],unchangedSource=b['sourceChanges'])
if __name__=='__main__':
    old,new,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);d=measure(old,new);out.write_text(json.dumps(d,indent=2)+'\n');print('exact .63→.64 unchanged-source migration, warm no-op, fresh equals migrated')
