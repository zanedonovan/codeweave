"""Measure checked census, SQL rank and source admission on the same CLI and ordinary files."""
from pathlib import Path
from contextlib import closing
import argparse,hashlib,json,os,sqlite3,subprocess,tempfile

def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def measure(cli,before):
    env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_','GIT_'))}
    with tempfile.TemporaryDirectory() as t:
        temp=Path(t);root=temp/'checkout';root.mkdir();db=temp/'graph.sqlite';home=temp/'home';home.mkdir()
        env.update(HOME=str(home),XDG_CONFIG_HOME=str(home),GIT_CONFIG_GLOBAL=os.devnull,GIT_CONFIG_NOSYSTEM='1')
        files={'a/x.generated.go':'MergeRecord','z/current.go':'MergeRecord','TestFixtures/stub.generated.go':'FixtureHint',
               'y/ordinary.generated.notes.go':'StillOrdinary','q.generated.go/ordinary.go':'OrdinaryInDir'}
        for name,fn in files.items():
            dest=root/name;dest.parent.mkdir(exist_ok=True,parents=True);dest.write_text(f'package corpus\nfunc {fn}() int {{ return 1 }}\n')
        def run(*cmd):
            out=subprocess.run([cli,'--repo','r','--db',db,*cmd,'--json'],cwd=root,env=env,check=True,capture_output=True,timeout=40)
            return json.loads(out.stdout)
        stats=run('census','.');index=run('index','.')
        assert index['published'] and index['files']==stats['indexableFiles']==5
        with closing(sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)) as c:
            assert dict(c.execute("select path,name from node where repo='r' and kind='function'"))==files
            assert c.execute("select count(*) from file where repo='r' and source is not null").fetchone()==(0,)
        ranking=[n['filePath'] for n in run('query','MergeRecord')['nodes'] if n['name']=='MergeRecord']
        lex_first,hand='a/x.generated.go','z/current.go'
        assert ranking==([lex_first,hand] if before else [hand,lex_first]),ranking
        roles=stats['rolesByLanguage']['go']
        assert roles==dict(code=4 if before else 3,fixture=1,test=0,generated=0 if before else 1),roles
        return dict(cli_sha256=digest(cli),verifier_sha256=digest(Path(__file__)),observed_roles=roles,
                    indexed_files=index['files'],retained_sources=0,observed_exact_ranking=ranking,
                    archived_files_and_declarations=files)

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('cli',type=Path);p.add_argument('out',type=Path)
    p.add_argument('--historical',action='store_true');a=p.parse_args()
    v=measure(a.cli.resolve(),a.historical);a.out.write_text(json.dumps(v,indent=2)+'\n');print(v)
