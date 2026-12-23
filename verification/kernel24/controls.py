#!/usr/bin/env python3
"""Public Ruby/PHP origin metadata and explicit C++ recovery; no fixture execution."""
import argparse,hashlib,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
SRCS={'a/widget.rb':"class Widget\n  include Comparable\n  def touch; ping(); end\nend\n",'b/W.php':"<?php\nclass W {\n  use SoftDeletes;\n  function go(){ ping(); }\n}\n"}
OP="struct It { int operator*() const { return 1; } };\n/* 🧭 */ int read_it(const It &it) { return it.operator *(); }\n"
def run(up,cli,probe,legacy):
    expected_origins={}
    # Real unmodified WASM, independent of both native products.
    code="""const g=require(process.argv[1]+'/dist/extraction/grammars'),e=require(process.argv[1]+'/dist/extraction');(async()=>{await g.initGrammars();await g.loadGrammarsForLanguages(['php','ruby','cpp']);const o={};for(const [p,s]of Object.entries(JSON.parse(require('fs').readFileSync(0,'utf8')))){const l=p.endsWith('.php')?'php':p.endsWith('.cpp')?'cpp':'ruby';o[p]=e.extractFromSource(p,s,l).unresolvedReferences.map(x=>[x.referenceKind,x.referenceName,x.filePath??null,x.line,x.column]);}console.log(JSON.stringify(o));})().catch(e=>{console.error(e);process.exit(1)})"""
    wasm=json.loads(subprocess.check_output(['node','-e',code,up],input=json.dumps(SRCS|{'op.cpp':OP}).encode(),env=dict(os.environ,SPANNERCG_KERNEL='0')))
    for p,s in (SRCS|{'op.cpp':OP}).items():
        lang='ruby' if p.endswith('.rb')else 'php'if p.endswith('.php')else'cpp'
        resp=json.loads(subprocess.check_output([probe],input=json.dumps(dict(op='extract',path=p,source=s,language=lang)).encode()))
        if p=='op.cpp':
            expected_origins[p]=[x for x in wasm[p]if x[1]=='it.operator*'];assert len(expected_origins[p])==1
            if legacy:assert resp.get('nativeExtractionError');continue
        obs=[[r['referenceKind'],r['referenceName'],r.get('filePath'),r['line'],r['column']]for r in resp['facts']['references']]
        if p!='op.cpp':
            assert {x[0]for x in wasm[p]}=={'implements','calls'} and all(x[2]==(p if x[0]=='implements' else None)for x in wasm[p])
            expected_origins[p]=wasm[p]
        wanted=[list(x)for x in wasm[p]]
        if legacy:
            for x in wanted:x[2]=None
        assert sorted(obs)==sorted(wanted),(p,obs,wanted)
    with tempfile.TemporaryDirectory() as tmp:
        tmp=Path(tmp);root=tmp/'repo';root.mkdir();db=tmp/'warm.db'
        def put(p,s):
            f=root/p;f.parent.mkdir(exist_ok=True,parents=True);f.write_bytes(s.replace('\n','\r\n').encode())
        def invoke(db,action):
            return subprocess.run([cli,'--db',db,'--repo','proof',action,root,'--json'],capture_output=True,timeout=45)
        def read(db):
            with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
                rows=[json.loads(s)for s, in c.execute('SELECT data FROM file ORDER BY path')]
                assert not c.execute('SELECT 1 FROM file WHERE source IS NOT NULL').fetchone()
            return [(g['path'],sorted((r['referenceKind'],r['referenceName'],r.get('filePath'),r['line'],r['column']) for r in g['references']),g['edges'],g['diagnostics']) for g in rows]
        snapshots={}
        def compare(label,act='sync'):
            r=invoke(db,act);assert r.returncode==0,(label,r.stderr)
            rows=read(db)
            with tempfile.TemporaryDirectory(dir=tmp) as w:
                fresh=Path(w)/'fresh.db';b=invoke(fresh,'index');assert b.returncode==0,b.stderr
                assert rows==read(fresh),label
            snapshots[label]=hashlib.sha256(json.dumps(rows,sort_keys=True).encode()).hexdigest()
            for p,refs,_,_ in rows:
                if p.endswith(('.rb','.php')):assert refs and all(f==(p if not legacy and k=='implements'else None)for k,_,f,*_ in refs),(p,refs)
            return rows
        for p,s in SRCS.items():put(p,s)
        pri=compare('positive','index');assert compare('untouched')==pri
        put('a/widget.rb',SRCS['a/widget.rb'].replace('Comparable','Renamed'));edited=compare('changed_mixin')
        assert any(q[1]=='Renamed' for p,rs,_,_ in edited if p=='a/widget.rb' for q in rs)
        (root/'a/widget.rb').rename(root/'a/renamed.rb');compare('source_renamed')
        (root/'a/renamed.rb').rename(root/'a/widget.rb');put('a/widget.rb',SRCS['a/widget.rb']);assert compare('restored')==pri
        put('op.cpp',OP)
        def compile_cpp():return subprocess.run(['g++','-std=c++17','-Wall','-Werror','-fsyntax-only',root/'op.cpp'],capture_output=True,timeout=20).returncode
        assert compile_cpp()==0
        if legacy:assert invoke(db,'sync').returncode and read(db)==pri
        else:
            good=compare('valid_operator');
            # Resolution may consume the unresolved use into a source-bound edge.
            pg=next(g for g in good if g[0]=='op.cpp')
            assert any(r[1]=='it.operator*'for r in pg[1]) or any(e['kind']=='calls' and e.get('line')==2 for e in pg[2])
            assert any('cpp_explicit_member_operator' in d for d in pg[3])
        previous=read(db);put('op.cpp',OP+'int bad = (;\n');assert compile_cpp()!=0
        assert invoke(db,'sync').returncode!=0 and read(db)==previous,'invalid parse must leave snapshot unchanged'
        (root/'op.cpp').unlink();assert compare('source_removed')==pri
    return dict(binary_sha256=sha(cli),probe_sha256=sha(probe),verifier_sha256=sha(Path(__file__)),legacy=legacy,original_wasm=expected_origins,fresh_warm=snapshots,compiler=subprocess.check_output(['g++','--version'],text=True).splitlines()[0],compiler_only=True,rollback_verified=True,source_retained=False)
if __name__=='__main__':
    a=argparse.ArgumentParser()
    for k in ('up','cli','probe','out'):a.add_argument(k,type=Path)
    a.add_argument('--legacy',action='store_true');p=a.parse_args();p.out.write_text(json.dumps(run(p.up.resolve(),p.cli.resolve(),p.probe.resolve(),p.legacy),indent=2)+'\n')
