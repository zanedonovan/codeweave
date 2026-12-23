"""One real .64 archive, two readers, .65 repair and an independent fresh index."""
from contextlib import closing
from pathlib import Path
import json, os, sqlite3, subprocess, sys, tempfile
from check import digest

def run(old, new):
    files={'a/x.generated.go':'MergeRecord','z/current.go':'MergeRecord','TestFixtures/stub.generated.go':'FixtureHint',
           'y/ordinary.generated.notes.go':'StillOrdinary','q.generated.go/ordinary.go':'OrdinaryInDir'}
    with tempfile.TemporaryDirectory() as work:
        area=Path(work);root=area/'repo';root.mkdir();home=area/'home';home.mkdir()
        archive=area/'in-place.sqlite';shadow=area/'independent.sqlite'
        for file,name in files.items():
            dest=root/file;dest.parent.mkdir(exist_ok=True,parents=True);dest.write_text(f'package corpus\nfunc {name}() int {{ return 1 }}\n')
        env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','GIT_','CODEWEAVE_'))}
        env.update(HOME=str(home),XDG_CONFIG_HOME=str(home),GIT_CONFIG_GLOBAL=os.devnull,GIT_CONFIG_NOSYSTEM='1')
        def call(cli,db,*args):
            e={**env,'LLVM_PROFILE_FILE':'/dev/null'} if cli==old else env
            p=subprocess.run([cli,'--db',db,'--repo','r',*args,'--json'],cwd=root,env=e,check=True,capture_output=True,timeout=40)
            return json.loads(p.stdout)
        def sql(c):
            return {
                'revision':c.execute("select revision from repo where id='r'").fetchone()[0],
                'files':c.execute("select path,language,json_extract(data,'$.contentHash'),source from file where repo='r' order by 1").fetchall(),
                'nodes':c.execute("select id,path,qname,kind,start_line,end_line from node where repo='r' order by 1").fetchall(),
                'edges':c.execute("select src,dst,kind,line,col,provenance from edge where repo='r' order by 1,2,3,4,5,6").fetchall()}
        def read(db):return sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True,isolation_level=None)
        before=call(old,archive,'index','.');old_stats=call(old,archive,'census','.')['rolesByLanguage']['go']
        def rank(cli): return [r['filePath']for r in call(cli,archive,'query','MergeRecord')['nodes']if r['name']=='MergeRecord']
        old_rank=rank(old);fixed_rank=rank(new)
        assert old_rank==['a/x.generated.go','z/current.go'] and fixed_rank==list(reversed(old_rank))
        assert old_stats==dict(code=4,fixture=1,generated=0,test=0)
        fixed_stats=call(new,archive,'census','.')['rolesByLanguage']['go'];assert fixed_stats==dict(code=3,fixture=1,generated=1,test=0)
        with closing(read(archive)) as pinned:
            pinned.execute('begin');original=sql(pinned);assert original['revision']==before['revision']
            changed=call(new,archive,'index','.');assert changed['published'] and changed['revision']!=before['revision']
            assert sql(pinned)==original
            warm=call(new,archive,'sync','.');assert not warm['published'] and warm['revision']==changed['revision'] and rank(new)==fixed_rank
            fresh=call(new,shadow,'index','.')
            with closing(read(archive)) as a, closing(read(shadow)) as b:
                now=sql(a);assert now==sql(b) and now['revision']==fresh['revision']==changed['revision']
                assert len(now['files'])==5 and all(v[3] is None for v in now['files'])
                assert {k:v for k,v in now.items() if k!='revision'}=={k:v for k,v in original.items()if k!='revision'}
        def summary(v):return {k:v[k]for k in ('revision','published','files','extracted','reused')}
        return dict(old_cli_sha256=digest(old),new_cli_sha256=digest(new),verifier_sha256=digest(Path(__file__)),
                    old=summary(before),upgrade=summary(changed),warm=summary(warm),fresh=summary(fresh),
                    old_census=old_stats,new_census=fixed_stats,old_rank=old_rank,new_reader_rank_before_reindex=fixed_rank,
                    old_pinned_read_survived=True,unchanged_projected_graph=True,fresh_matches_upgraded=True)
if __name__=='__main__':
    old,new,out=map(lambda x:Path(x).resolve(),sys.argv[1:]);v=run(old,new);out.write_text(json.dumps(v,indent=2)+'\n');print(v)
