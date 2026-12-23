"""Nonvacuous E2E controls for the local original bodies. Every inspected path is a temp fixture."""
import argparse,contextlib,hashlib,json,os,sqlite3,subprocess,tempfile
from pathlib import Path


def sha(path):
    with path.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()


def query(cx):
    rev, = cx.execute("select revision from repo where id='r'").fetchone()
    facts = {}
    for name,q in {
      'files':"select path,language,data from file where repo='r' order by path",
      'nodes':"select id,kind,name,path from node where repo='r' order by id",
      'edges':"select src,dst,kind,line,col,provenance from edge where repo='r' order by 1,2,3,4,5,6",
    }.items():facts[name]=list(cx.execute(q))
    assert cx.execute("select count(*) from file where repo='r' and source is not null").fetchone()==(0,)
    return rev,hashlib.sha256(json.dumps(facts,sort_keys=True,separators=(',',':')).encode()).hexdigest()


@contextlib.contextmanager
def reader(db):
    with contextlib.closing(sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True,isolation_level=None)) as c:
        c.execute('begin');yield c


def run(cli):
 with tempfile.TemporaryDirectory() as work:
    area=Path(work).resolve();home=area/'home';home.mkdir();root=area/'checkout';root.mkdir()
    env={k:v for k,v in os.environ.items() if not k.startswith(('GIT_','SPANNERCG_','CODEWEAVE_'))}
    env.update(HOME=str(home),XDG_CONFIG_HOME=str(home),GIT_CONFIG_NOSYSTEM='1',GIT_CONFIG_GLOBAL=os.devnull)
    def cmd(*args,db=None,ok=True,raw=False):
        a=[cli,*(['--db',db] if db else []),'--repo','r',*args]
        p=subprocess.run(a,cwd=root,env=env,capture_output=True,timeout=45)
        if ok and p.returncode!=0:raise ValueError(p.stderr.decode()[-1800:])
        if not ok:
            assert p.returncode!=0 and not p.stdout
            return p.stderr.decode()
        return p.stdout.decode() if raw else json.loads(p.stdout)
    def git(*args):
        return subprocess.run(['git',*args],cwd=root,env=env,capture_output=True,timeout=10)
    assert git('init','-q').returncode==0
    src=root/'src';src.mkdir()
    for i in range(120):
        (src/f'm{i}.ts').write_text(f"import {{ f{i-1} }} from './m{i-1}';\nexport function f{i}() {{return f{i-1}()}}\n"
                                    if i else 'export function f0() {return 1}\n')
    (src/'entry.ts').write_text("import {f119} from './m119';\nexport function entry() {return f119()}\n")
    (src/'decoy.ts').write_text('export function decoy() {return "f0 not a function call"}\n')
    v=cmd('index','.');db=root/'.spannercg/index.sqlite3'
    rules=db.parent/'.gitignore'
    owned=['index.sqlite3','index.sqlite3-shm','index.sqlite3-wal','index.sqlite3-journal','index.sqlite3.writer.lock']
    for s in owned:assert git('check-ignore','--no-index','-q','.spannercg/'+s).returncode==0
    for s in ['.spannercg/.gitignore','.spannercg/not-mine.md','src/m0.ts','elsewhere/index.sqlite3']:
        assert git('check-ignore','--no-index','-q',s).returncode==1
    assert v['files']==122
    graph=cmd('callers','f0','--file','src/m0.ts','--limit','50')
    assert not graph['truncated'] and graph['root']['name']=='f0'
    nodes={n['id']:(n['filePath'],n['name'])for n in graph['nodes']}
    incoming={nodes[e['from']['id']] for e in graph['edges'] if e['kind']=='calls' and e['to']['id']==graph['root']['id']}
    assert incoming=={('src/m1.ts','f1')},incoming
    md=cmd('context','entry','--markdown','--max-nodes','10',raw=True)
    assert 'src/entry.ts' in md,md[:800]
    with reader(db) as old:
        before=query(old);assert before[0]==v['revision']
        edge_count,=old.execute("select count(*) from edge where repo='r'").fetchone()
        assert edge_count==v['structuralEdges']+v['heuristicEdges']
        actual_calls,=old.execute("select count(*) from edge where repo='r' and kind='calls'").fetchone()
        assert actual_calls>=120
        # A failed publication MUST NOT create an ignore entry even when one was removed.
        rules.unlink()
        (src/'added.ts').write_text('export const newValue=1;\n')
        (src/'m0.ts').write_text('export function corrected() {return 5}\n')
        (src/'m1.ts').unlink()
        broken=src/'bad.ts';broken.write_text('export function broken(\n  this is { not valid typescript at all\n')
        assert 'snapshot unchanged' in cmd('sync','.',ok=False);assert not rules.exists()
        with reader(db) as fresh:assert before==query(fresh)==query(old)
        broken.unlink()
        v2=cmd('sync','.');ch=v2['sourceChanges']
        assert set(ch['added'])=={'src/added.ts'} and set(ch['removed'])=={'src/m1.ts'} and set(ch['modified'])=={'src/m0.ts'}
        assert rules.exists() and any((n['filePath'],n['name'])==('src/m0.ts','corrected') for n in cmd('query','corrected')['nodes'])
        assert all(n['filePath']!='src/m1.ts' for n in cmd('query','f1','--limit','100')['nodes'])
        with reader(db) as fresh:after=query(fresh)
        assert before==query(old) and after[0]==v2['revision'] and after!=before
        counter=area/'outside.sqlite';cmd('index','.',db=counter)
        with reader(counter) as control:assert query(control)==after
        assert not (area/'.gitignore').exists()
        noop=cmd('sync','.');assert not noop['published'] and noop['revision']==after[0]
    # The 1.54 MB comment file is admitted by native, not by upstream's cap.
    huge=src/'commentOnly.ts';huge.write_text(('// '+'z'*1024+'\n')*1500)
    size=huge.stat().st_size
    assert set(cmd('sync','.')['sourceChanges']['added'])=={'src/commentOnly.ts'}
    with reader(db) as cx:
        kinds=cx.execute("select kind from node where repo='r' and path='src/commentOnly.ts' order by kind").fetchall()
        assert kinds==[('file',)] and not cx.execute('select path from file where source is not null').fetchall()
    assert not cmd('sync','.')['published']
    with huge.open('a') as f:f.write('// edited\n')
    assert set(cmd('sync','.')['sourceChanges']['modified'])=={'src/commentOnly.ts'}
    assert not cmd('sync','.')['published']
    return {'versioned_files_including_decoy':122,'source_caller':['src/m1.ts','f1'],
        'decoy_was_not_a_caller':True,'resolution_plus_extraction_edges':edge_count,'call_edges':actual_calls,
        'actual_default_retained_bodies':0,'old_graph':list(before),'new_graph':list(after),
        'fresh_independent_index_equals_sync':True,'old_snapshot_held_through_failed_sync_and_repair':True,
        'failed_sync_created_ignore_file':False,'git_ignored_exact_five_runtime_names':owned,
        'notes_and_ignore_file_not_hidden':True,'large_comment_bytes':size,'large_comment_node_kinds':[k[0] for k in kinds],
        'no_repeat_change_after_editing_large_file':True}


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--cli',required=True,type=Path);p.add_argument('--out',required=True,type=Path)
    opt=p.parse_args();cli=opt.cli.resolve(strict=True);result=run(cli)
    result.update(cli_sha256=sha(cli),script_sha256=sha(Path(__file__)))
    opt.out.write_text(json.dumps(result,indent=2)+'\n')
