"""One actual source -> admitted official compiler artifact -> explicit removal transition."""
import argparse
import json
from pathlib import Path
import sqlite3
import subprocess
import tempfile
from compiler import FIXTURE,digest,input_hashes
from public import facts,pairs,read_snapshot,held_snapshot,replace_files,query,invoke,verify,stable

def compiler_pairs(s):
    ids={n['id']:n for f in s['files']for n in f['nodes']}
    result=[]
    for f in s['files']:
        for e in f['edges']:
            meta=e['metadata']or{}
            if meta.get('derivedFrom')!='scip' or meta.get('dispatch')!='possible-virtual':continue
            assert e['kind']=='calls' and meta.get('runtimeVerified')is False
            a,b=ids[e['source']],ids[e['target']]
            result.append(([a['filePath'],a['startLine'],b['filePath'],b['startLine']],e))
    assert len({tuple(p)for p,e in result})==len(result)
    return sorted(result,key=lambda r:r[0])

def check(a):
    cases={r['name']:r for r in json.loads(FIXTURE.read_text())}
    row=cases[a.case];assert digest(a.artifact)==a.artifact_sha256
    want=sorted(row['candidates']);assert len(want)==3
    with tempfile.TemporaryDirectory()as w:
        w=Path(w);root=w/'src';root.mkdir();replace_files(root,{},row['files']);db=w/'warm.db'
        query(a.binary,db,root,'index',root);initial=verify(a.binary,a.graph,db,root,row,want);assert not compiler_pairs(initial)
        with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)as reader:
            reader.execute('BEGIN');before=held_snapshot(reader);assert before==initial
            report=query(a.binary,db,root,'sync',root,'--scip',a.artifact)
            assert report['published'] and held_snapshot(reader)==before
        covered=read_snapshot(db);assert not facts(covered)
        owned={f['path']for f in covered['files']if any(n['kind']=='file' and (n['metadata']or{}).get('scipDocumentHash') for n in f['nodes'])}
        assert owned=={p for p in row['files']if p.endswith('.java')},owned
        expected=want if a.expected_compiler else []
        actual=compiler_pairs(covered);assert [p for p,e in actual]==expected,actual
        for _,e in actual:
            with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)as cx:
                assert not cx.execute("SELECT 1 FROM direct_call_site WHERE repo='r' AND src=? AND dst=? AND line=? AND col=?",(e['source'],e['target'],e['line'],e['column'])).fetchone()
            sdk=invoke([a.graph,'callGraph',db,'r'],w,input=json.dumps({'id':e['source'],'depth':1}));assert sdk['revision']==covered['revision']
            hits=[z for z in sdk['result']['edges']if z['source']==e['source']and z['target']==e['target']and z['kind']=='calls'];assert hits and all(z.get('semantics')=='possible-virtual'for z in hits)
        fresh=w/'fresh.db';query(a.binary,fresh,root,'index',root,'--scip',a.artifact);assert read_snapshot(fresh)==covered
        again=query(a.binary,db,root,'sync',root,'--scip',a.artifact);assert not again['published']
        refusal=subprocess.run([a.binary,'--repo','r','--json','--db',db,'sync',root],cwd=w,capture_output=True,text=True,timeout=60)
        assert refusal.returncode!=0 and 'previous snapshot has SCIP' in refusal.stderr and read_snapshot(db)==covered
        with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)as reader:
            reader.execute('BEGIN');held=held_snapshot(reader);assert held==covered
            removed=query(a.binary,db,root,'sync',root,'--no-scip-guard');assert removed['published']and held_snapshot(reader)==held
        restored=verify(a.binary,a.graph,db,root,row,want);assert restored==initial and not compiler_pairs(restored)
        assert not query(a.binary,db,root,'sync',root)['published']
        return dict(case=a.case,fixture_sha256=digest(FIXTURE),input_sha256=input_hashes(row['files']),driver_sha256=digest(__file__),cli_sha256=digest(a.binary),graph_sdk_sha256=digest(a.graph),compiler_artifact_sha256=digest(a.artifact),producer_receipt_sha256=digest(a.producer_receipt),before_ast=pairs(initial),under_coverage_ast=pairs(covered),under_coverage_compiler=[p for p,e in actual],after_explicit_removal_ast=pairs(restored),covered_files=sorted(owned),unauthorized_removal_refused=True,pinned_readers_unchanged=True,covered_warm_fresh_equal=True,restored_warm_fresh_equal=True,unchanged_no_op=True,before_sha256=stable(initial),covered_sha256=stable(covered),restored_sha256=stable(restored),scope='Real independently produced/admitted compiler artifact on exactly the authored source. AST source-only candidate absent while covered; compiler navigation counted only if actual independent evidence permits. No runtime execution proof.')
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for k in ('binary','graph','artifact','producer_receipt','out'):p.add_argument('--'+k.replace('_','-'),type=Path,required=True)
    p.add_argument('--artifact-sha256',required=True);p.add_argument('--case',choices=('qualified_literal_overloads','unannotated_typed_overloads'),required=True);p.add_argument('--expected-compiler',type=int,choices=(0,3),required=True)
    a=p.parse_args()
    for k in ('binary','graph','artifact','producer_receipt'):setattr(a,k,getattr(a,k).resolve())
    result=check(a);a.out.write_text(json.dumps(result,indent=2)+'\n');print(a.case,len(result['before_ast']),len(result['under_coverage_ast']),len(result['under_coverage_compiler']),len(result['after_explicit_removal_ast']))
