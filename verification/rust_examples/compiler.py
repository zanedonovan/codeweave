#!/usr/bin/env python3
"""Check (never execute) Rust calls with Cargo offline, then inspect actual published CLI relationships."""
import argparse,hashlib,io,json,os,shutil,sqlite3,subprocess,tarfile,tempfile
from pathlib import Path
PUBLIC='f8a0bbff584dd5c055d02b44dff6852efa7d3f27'
EX='crates/core/examples/bench_text.rs'; STORE='crates/core/src/store.rs'; DROP='crates/core/src/query_cancel.rs'
HERE=Path(__file__).resolve().parent
def sha(f): return hashlib.sha256(f.read_bytes()).hexdigest()
def compile(p,args,expect=0):
    env=dict(os.environ,CARGO_INCREMENTAL='0',CARGO_PROFILE_DEV_DEBUG='0',CARGO_TARGET_DIR=str(p.parent/'compiler-target'),CARGO_NET_OFFLINE='true')
    r=subprocess.run(['cargo','check','--offline',*args,'--message-format=json'],cwd=p,env=env,capture_output=True,text=True,timeout=225)
    diagnostics=[]
    for line in r.stdout.splitlines():
        obj=json.loads(line)
        if obj['reason']=='compiler-message' and obj['message']['level']=='error':
            diagnostics.append((obj['message'].get('code') or {}).get('code'))
    if (r.returncode==0)!=(expect==0) or (expect!=0 and expect not in diagnostics and expect not in r.stderr):
        raise RuntimeError(f'unexpected Cargo outcome {args}: {r.returncode} {diagnostics} {r.stderr[-650:]}')
    return dict(command=['cargo','check','--offline',*args,'--message-format=json'],exit=r.returncode,diagnostics=diagnostics,matched_cargo_gate=expect if expect and expect not in diagnostics else None)
def archive(repo,destination):
    body=subprocess.check_output(['git','-C',repo,'archive',PUBLIC])
    with tarfile.open(fileobj=io.BytesIO(body),mode='r:') as a:
        for member in a:
            if member.isfile():
                p=(destination/member.name).resolve();assert p.is_relative_to(destination)
                p.parent.mkdir(parents=True,exist_ok=True);p.write_bytes(a.extractfile(member).read())
def issue(exe,db,args):
    return json.loads(subprocess.check_output([exe,'--repo','proof','--db',db,'--json',*args],timeout=130))
def sites(db,file):
    with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as c:
        sql="""select e.line,e.col,t.path,t.qname,t.start_line from edge e join node s on s.repo=e.repo and s.id=e.src join node t on t.repo=e.repo and t.id=e.dst where e.repo='proof' and s.path=? and e.kind='calls' order by e.line,e.col,t.path,t.id"""
        return [list(row) for row in c.execute(sql,(file,))]
def public(archive_root,exe,base):
    # The complete immutable project is the compiler input. Index the published core
    # subtree separately so no build artifacts are present in the indexed checkout.
    src=base/'upstream-src';archive(archive_root,src)
    checked=compile(src,['--locked','-p','cg-core','--example','bench_text'])
    import shutil
    graph=base/'project';shutil.copytree(src/'crates/core',graph/'crates/core')
    db=base/'public.sqlite';idx=issue(exe,db,['index',graph]);points=sites(db,EX)
    actual=issue(exe,db,['callees','main','--file',EX,'--limit','80'])
    assert not actual['truncated']
    def targets(result):return sorted({(x['filePath'],x['name'])for x in result['nodes']})
    nodes=targets(actual)
    assert [38,16,STORE,'Store::open',60] in points and [47,12,STORE,'Store::open_read_only',63] in points and not any(v[0]==46 and v[2]==DROP for v in points),(points,nodes)
    assert (STORE,'open') in nodes and (STORE,'open_read_only') in nodes and (DROP,'drop') not in nodes,nodes
    for target in ['open','open_read_only']:
        got=issue(exe,db,['callers',target,'--file',STORE,'--limit','80']);assert not got['truncated'] and (EX,'main') in targets(got)
    return dict(commit=PUBLIC,indexed=idx['files'],compiler=checked,sha256={p:sha(graph/p)for p in [EX,STORE,DROP,'crates/core/src/lib.rs','crates/core/Cargo.toml']},callSites=points,publicCallees=nodes)
def controls(exe,base):
    p=base/'fixture';base_src="use local_dep::Archive as Db;\nfn main(){ let val=Db::open(42); drop(val); }\n"
    def put(path,s):
        f=p/path;f.parent.mkdir(parents=True,exist_ok=True);f.write_text(s)
    pkg="[package]\nname='app'\nversion='0.1.0'\nedition='2021'\nautoexamples=false\n"
    manifest=pkg+"[[example]]\nname='demo'\npath='samples/entry.rs'\n[dev-dependencies]\nlocal_dep={path='lib',package='registrar'}\n"
    put('Cargo.toml',manifest);put('src/lib.rs','pub fn application(){}\n');put('samples/entry.rs',base_src)
    put('lib/Cargo.toml',"[package]\nname='registrar'\nversion='0.1.0'\nedition='2021'\n")
    put('lib/src/lib.rs','mod inner; pub use inner::Store as Archive;\n')
    put('lib/src/inner.rs','pub struct Store{pub n:u8}\nimpl Store {pub fn open(n:u8)->Self{Self{n}} pub(crate) fn restricted()->Self{Self{n:0}}}\n')
    db=base/'control.sqlite';rows=[]
    for case,cmd,expected,src,ok_graph in [
        ('renamed dev dependency in explicit example',['--example','demo'],0,base_src,True),
        ('private associated fn',['--example','demo'],'E0624',base_src.replace('open(42)','restricted()'),False),
        ('local alias shadow',['--example','demo'],'E0599',base_src.replace('let val=','type Db = i32; let val='),False),
        ('wrong argument count',['--example','demo'],'E0061',base_src.replace('open(42)','open()'),False),
        ('nongeneric function with turbofish',['--example','demo'],'E0107',base_src.replace('open(42)','open::<u16>(42)'),False),
        ('restored',['--example','demo'],0,base_src,True),
    ]:
        put('samples/entry.rs',src);oracle=compile(p,cmd,expected);idx=issue(exe,db,['sync' if db.exists() else 'index',p]);edges=sites(db,'samples/entry.rs');visible=any(r[2:4]==['lib/src/inner.rs','Store::open']for r in edges)
        assert visible==ok_graph and not any(r[3]=='Store::restricted'for r in edges),(case,edges)
        rows.append(dict(case=case,compiler=oracle,source_sha256=sha(p/'samples/entry.rs'),edges=edges))
    # Binary root cannot use the same path dev-dependency that was valid in the example.
    put('src/bin/bad.rs',base_src);oracle=compile(p,['--bin','bad'],'E0432');issue(exe,db,['sync',p]);assert not sites(db,'src/bin/bad.rs')
    rows.append(dict(case='dev-only invalid from bin',compiler=oracle,edges=[]))
    for case,conf,expected in [
        ('target gated without active features',manifest.replace("name='demo'", "name='demo'\nrequired-features=['opt']")+"[features]\nopt=[]\n","requires the features:"),
        ('autoexamples disabled and no explicit target',pkg+"[dev-dependencies]\nlocal_dep={path='lib',package='registrar'}\n","no example target named"),
    ]:
        put('Cargo.toml',conf);oracle=compile(p,['--example','demo'],expected);idx=issue(exe,db,['sync',p])
        assert idx['published'] and idx['sourceChanges']['modified']==[] and not sites(db,'samples/entry.rs')
        rows.append(dict(case=case,compiler=oracle,edges=[],manifest_sha256=sha(p/'Cargo.toml')))
    return rows
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('repository',type=Path);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    with tempfile.TemporaryDirectory() as w:
        b=Path(w);exe=b/'codeweave';shutil.copy2(a.binary.resolve(),exe);data=dict(compiler=subprocess.check_output(['rustc','--version']).decode().strip(),binary_sha256=sha(exe),runner_sha256=sha(HERE/'compiler.py'), public=public(a.repository,exe,b),compiler_controls=controls(exe,b),scope='Compilation only; the benchmark and sample applications are never executed. Native rows show navigation from source, not a rustc or runtime trace.')
        a.out.write_text(json.dumps(data,indent=2)+'\n');print('exact public 2/2 positive + 1 negative; compiler scenarios:',len(data['compiler_controls']))
