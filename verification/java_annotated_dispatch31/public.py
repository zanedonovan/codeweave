"""Actual source-only possible virtual navigation, original and authored, CLI+SQLite+SDK."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile
from compiler import HERE,FIXTURE,PIN,SOURCE_SHA,digest,input_hashes,literal

BASE='src/main/java/com/example/user/'
ORIGINAL_PAIR=[BASE+'service/UserService.java',2,BASE+'service/impl/UserServiceImpl.java',5]
def stable(o):return hashlib.sha256(json.dumps(o,sort_keys=True,separators=(',',':')).encode()).hexdigest()
def read_snapshot(db):
    with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)as cx:
        return held_snapshot(cx)
def held_snapshot(cx):
    rev=cx.execute("SELECT revision FROM repo WHERE id='r'").fetchone()[0]
    assert not cx.execute('SELECT 1 FROM file WHERE source IS NOT NULL').fetchone()
    fs=[json.loads(f)for f, in cx.execute("SELECT data FROM file WHERE repo='r' ORDER BY path")]
    for f in fs:
        assert f.get('source')is None
        for k in ('nodes','edges','references'):f[k]=sorted(f.get(k,[]),key=lambda v:json.dumps(v,sort_keys=True))
    return dict(revision=rev,files=fs)
def facts(s):
    ids={n['id']:n for f in s['files']for n in f['nodes']}
    found=[]
    for f in s['files']:
        for e in f['edges']:
            if (e['metadata'] or {}).get('evidence')!='declared-direct-implements':continue
            a,b=ids[e['source']],ids[e['target']]
            assert e['kind']=='calls' and e['provenance']=='heuristic' and e['metadata']['dispatch']=='possible-virtual'
            assert e['metadata']['runtimeVerified']is False and 'derivedFrom'not in e['metadata'] and e['metadata'].get('ordinaryDirect')is not True
            assert a['filePath']==f['path'] and a['startLine']<=e['line']<=a['endLine'] and e['column']is not None
            found.append((tuple([a['filePath'],a['startLine'],b['filePath'],b['startLine']]),e))
    assert len({p for p,e in found})==len(found)
    return sorted(found,key=lambda row:row[0])
def pairs(s):return [list(p)for p,e in facts(s)]
def invoke(argv,cwd,input=None,old=False):
    env={**os.environ,'NO_COLOR':'1'}
    if old:env['LLVM_PROFILE_FILE']=os.devnull
    result=subprocess.run(list(map(str,argv)),cwd=cwd,input=input,capture_output=True,text=True,env=env,timeout=60)
    if result.returncode:raise AssertionError((result.returncode,result.stderr.splitlines()[-4:]))
    return json.loads(result.stdout)
def query(exe,db,root,*args,old=False):return invoke([exe,'--repo','r','--json','--db',db,*args],root.parent,old=old)
def replace_files(root,prev,files):
    for p in set(prev)-set(files):(root/p).unlink()
    for k,v in files.items():
        target=root/k;target.parent.mkdir(parents=True,exist_ok=True);target.write_bytes(v.encode());assert digest(target)==input_hashes({k:v})[k]
def old_measure(up,exe):
    rows=[dict(name='exact_original_327',files=literal(up),candidates=[ORIGINAL_PAIR]),*json.loads(FIXTURE.read_text())]
    r=[]
    with tempfile.TemporaryDirectory()as w:
        w=Path(w);root=w/'src';root.mkdir();prev={}
        for i,row in enumerate(rows):
            replace_files(root,prev,row['files']);prev=row['files'];db=w/(str(i)+'.db')
            q=query(exe,db,root,'index',root,old=True);s=read_snapshot(db);observed=pairs(s)
            if row['name']=='exact_original_327':
                assert observed==[]
                ids={n['id']:n for f in s['files']for n in f['nodes']}
                actual=sorted([ids[e['source']]['filePath'],ids[e['source']]['name'],e['kind'],ids[e['target']]['filePath'],ids[e['target']]['name']]for f in s['files']for e in f['edges']if ids[e['source']]['kind']=='method' and ids[e['target']]['kind']=='method')
            else:actual=None
            r.append(dict(name=row['name'],input_sha256=input_hashes(row['files']),actual_candidates=observed,natural_method_edges=actual,revision=q['revision']))
    return dict(upstream=PIN,source_sha256=SOURCE_SHA,fixture_sha256=digest(FIXTURE),driver_sha256=digest(__file__),cli_sha256=digest(exe),cases=r)
def verify(exe,probe,db,root,row,expected):
    s=read_snapshot(db);actual=pairs(s);assert actual==sorted(expected),(row['name'],actual,expected)
    for _,e in facts(s):
        with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as cx:
            assert not cx.execute("SELECT 1 FROM direct_call_site WHERE repo='r' AND src=? AND dst=? AND line=? AND col=?",(e['source'],e['target'],e['line'],e['column'])).fetchone()
        for op,subject in [('callees',e['source']),('callers',e['target']),('impact',e['target'])]:
            result=query(exe,db,root,op,subject,*(['--depth','1']if op=='impact'else []));assert not result['truncated']
            assert result['revision']==s['revision']
            hits=[z for z in result['edges']if z['from']['id']==e['source'] and z['to']['id']==e['target'] and z['kind']=='calls']
            assert hits and all(z['semantics']=='possible-virtual'for z in hits),(op,hits)
        q=invoke([probe,'callGraph',db,'r'],root.parent,input=json.dumps({'id':e['source'],'depth':1}));assert q['revision']==s['revision']
        hits=[z for z in q['result']['edges']if z['source']==e['source']and z['target']==e['target']and z['kind']=='calls']
        assert hits and all(z.get('semantics')=='possible-virtual'for z in hits),hits
    # The staticFlow feature currently certifies only JS-family functions. A
    # navigation fact at a Java declaration must not become positive flow.
    flow=query(exe,db,root,'explore','read','stop');assert '"staticFlow"'not in json.dumps(flow)
    return s

def measure(up,old,exe,probe,old_receipt,stage):
    baseline=json.loads(old_receipt.read_text());assert baseline['cli_sha256']==digest(old) and baseline['fixture_sha256']==digest(FIXTURE) and baseline['driver_sha256']==digest(__file__)
    original=dict(name='exact_original_327',files=literal(up),candidates=[ORIGINAL_PAIR]);rows=[original,*json.loads(FIXTURE.read_text())]
    assert [(r['name'],input_hashes(r['files']))for r in rows]==[(r['name'],r['input_sha256'])for r in baseline['cases']]
    results=[];migration=None
    with tempfile.TemporaryDirectory()as w:
        w=Path(w);root=w/'src';root.mkdir();prev={};warm=w/'warm.db'
        for i,row in enumerate(rows):
            replace_files(root,prev,row['files']);prev=row['files']
            report=query(exe,warm,root,'index' if i==0 else 'sync',root)
            fresh=w/('fresh'+str(i)+'.db');query(exe,fresh,root,'index',root)
            a=verify(exe,probe,warm,root,row,row['candidates']);b=read_snapshot(fresh);assert a==b,row['name']
            again=query(exe,warm,root,'sync',root);assert not again['published']and again['extracted']==0
            results.append(dict(name=row['name'],input_sha256=input_hashes(row['files']),actual_candidates=pairs(a),snapshot_sha256=stable(a),published=report['published'],extracted=report['extracted'],reused=report['reused']))
        # Restore exact original after all controls. The old archive migration
        # is evaluated only from the actual current epoch, not stage wishes.
        replace_files(root,prev,original['files']);prior=w/'prior.db';query(old,prior,root,'index',root,old=True)
        with sqlite3.connect(prior.resolve().as_uri()+'?mode=ro',uri=True)as reader:
            reader.execute('BEGIN');before=held_snapshot(reader);assert pairs(before)==[]
            report=query(exe,prior,root,'sync',root);after=read_snapshot(prior)
            assert held_snapshot(reader)==before
            if stage=='final':
                assert report['published']and report['extracted']>0 and not report['sourceChanges']['modified'];verify(exe,probe,prior,root,original,original['candidates']);assert pairs(after)==original['candidates']
                repeat=query(exe,prior,root,'sync',root);assert not repeat['published']
            else:
                assert not report['published']and pairs(after)==[]
            migration=dict(old=before['revision'],new=after['revision'],published=report['published'],extracted=report['extracted'],reused=report['reused'],pinned_reader_unchanged=True,actual_candidates=pairs(after))
    return dict(upstream=PIN,source_sha256=SOURCE_SHA,fixture_sha256=digest(FIXTURE),driver_sha256=digest(__file__),stage=stage,previous_receipt_sha256=digest(old_receipt),previous_cli_sha256=digest(old),cli_sha256=digest(exe),graph_sdk_sha256=digest(probe),cases=results,migration=migration,scope='Actual fresh/warm/no-op source-qualified possible declaration navigation, not invocation, bean selection or positive direct static-flow.')
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for k in ('upstream','previous','out'):p.add_argument('--'+k,type=Path,required=True)
    for k in ('binary','graph','old_receipt'):p.add_argument('--'+k.replace('_','-'),type=Path)
    p.add_argument('--stage',choices=('old','stage','final'),required=True);a=p.parse_args()
    if a.stage=='old':r=old_measure(a.upstream.resolve(),a.previous.resolve())
    else:r=measure(a.upstream.resolve(),a.previous.resolve(),a.binary.resolve(),a.graph.resolve(),a.old_receipt.resolve(),a.stage)
    a.out.write_text(json.dumps(r,indent=2)+'\n');print(a.stage,len(r['cases']),sum(len(x['actual_candidates'])for x in r['cases']))
