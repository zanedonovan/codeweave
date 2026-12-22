"""Recheck two direct Store calls and one unrelated Drop candidate in an unmodified public example.

Run after verification/quality/public_graph.py created independent scoped databases.
"""
import argparse
import hashlib
import json
import os
import sqlite3
import subprocess
from pathlib import Path

PROJECT = 'f8a0bbff584dd5c055d02b44dff6852efa7d3f27'
REF = '0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
REPO = 'codeweave-e2e'
BENCH = 'crates/core/examples/bench_text.rs'
STORE = 'crates/core/src/store.rs'
DROP = 'crates/core/src/query_cancel.rs'
LIB = 'crates/core/src/lib.rs'
def sha(p):
    with p.open('rb') as f: return hashlib.file_digest(f,'sha256').hexdigest()
def get(args,env):
    return json.loads(subprocess.check_output(args,env=env,timeout=90,stderr=subprocess.PIPE))
def rows(x):
    if isinstance(x,dict):
        yield x
        for v in x.values():yield from rows(v)
    elif isinstance(x,list):
        for v in x:yield from rows(v)
def edges(db,port):
    con=sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)
    with con:
        if port:
            ns=con.execute('select id,path,name,start_line from node where repo=?',(REPO,))
            es='select src,dst,kind,line,col from edge where repo=?'
        else:
            ns=con.execute('select id,file_path,name,start_line from nodes')
            es='select source,target,kind,line,col from edges'
        nodes={row[0]:row[1:] for row in ns}
        mains=[n for n in nodes.values() if n[1]=='main']
        assert mains==[(BENCH,'main',10)],mains
        return {(nodes[a],nodes[b],line,col) for a,b,k,line,col in con.execute(es,(REPO,) if port else ()) if k=='calls' and a in nodes and b in nodes and nodes[a]==mains[0]}
def run(a):
    w=a.work.resolve()/'scoped'; up=a.upstream.resolve(); native=a.binary.resolve()
    assert subprocess.check_output(['git','-C',up,'rev-parse','HEAD'],text=True).strip()==REF
    inp=w/'input'; hashes={}
    for rel in (BENCH,STORE,DROP,LIB):
        b=(inp/rel).read_bytes(); assert b==subprocess.check_output(['git','-C',a.project,'show',PROJECT+':'+rel])
        hashes[rel]=hashlib.sha256(b).hexdigest()
    assert 'cg_core::' in (inp/BENCH).read_text().splitlines()[3] and 'Store' in (inp/BENCH).read_text().splitlines()[3]
    assert 'pub use store::Store' in (inp/LIB).read_text() and 'impl Store {' in (inp/STORE).read_text().splitlines()[58]
    assert 'impl Drop for Reset' in (inp/DROP).read_text().splitlines()[23]
    env=dict(os.environ,HOME=str(a.work.resolve()/'home'),XDG_CONFIG_HOME=str(a.work.resolve()/'home'),SPANNERCG_NO_DAEMON='1',SPANNERCG_NO_WATCH='1',SPANNERCG_WORKERS='1')
    orig=get(['node',up/'dist/bin/codegraph.js','callees','main','-p',w/'working-original','--limit','100','--json'],env)
    nat=get([native,'--repo',REPO,'--db',w/'graph.sqlite','callees','main','--limit','100','--json'],env)
    assert nat['root']['filePath']==BENCH and not nat['truncated']
    ref_decls={(x['filePath'],x['name'],x['startLine']) for x in rows(orig) if {'filePath','name','startLine'}<=x.keys()}
    mapped={x['id']:(x['filePath'],x['name'],x['startLine']) for x in nat['nodes']}
    nat_edges={(mapped[x['to']['id']],x['line'],x['column']) for x in nat['edges'] if x['kind']=='calls' and x['from']['id']==nat['root']['id']}
    re=edges(w/'working-original/.spannercg/spannercg.db',False); ne=edges(w/'graph.sqlite',True)
    cases=[]
    for name,p,call,col,decl,expected,expr,defn in [('open',STORE,38,16,60,True,'Store::open(&path)','pub fn open('),('open_read_only',STORE,47,12,63,True,'Store::open_read_only(&path)','pub fn open_read_only('),('drop',DROP,46,4,25,False,'drop(w)','fn drop(')]:
        assert expr in (inp/BENCH).read_text().splitlines()[call-1] and defn in (inp/p).read_text().splitlines()[decl-1]
        dst=(p,name,decl);key=((BENCH,'main',10),dst,call,col)
        assert dst in ref_decls and key in re,(dst,re)
        seen=key in ne
        assert seen==((dst,call,col) in nat_edges), (dst,seen,nat_edges)
        cases.append(dict(caller=[BENCH,'main',10],target=dst,call_line=call,call_column=col,expected=expected,reference_natural_call_site=key in re,reference_callees_lists_definition=dst in ref_decls,port_natural_call_site=seen,port_callees_includes_site=(dst,call,col) in nat_edges))
    return dict(project_commit=PROJECT,reference=REF,binary_sha256=sha(native),input_hashes=hashes,scope='25-file unchanged public cg-core subtree. Declared direct associated calls in compiled source, not a measured runtime trace; Reset::drop does not belong to Store. This does not estimate full graph precision/recall.',cases=cases,source_requirement_pass=all(c['port_natural_call_site']==c['expected'] for c in cases))
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for key in ('upstream','project','binary','work','out'):p.add_argument(key,type=Path)
    p.add_argument('--strict',action='store_true'); a=p.parse_args();d=run(a);a.out.write_text(json.dumps(d,indent=2)+'\n');print('exact positive(s)/negative(s)',[(c['target'][1],c['expected'],c['port_natural_call_site']) for c in d['cases']]);raise SystemExit(a.strict and not d['source_requirement_pass'])
