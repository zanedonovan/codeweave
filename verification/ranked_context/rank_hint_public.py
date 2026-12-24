"""Actual CLI/rmcp no-retain ranking and revision-lifecycle controls."""
import argparse
import hashlib
import importlib.util
import json
import os
import pathlib
import sqlite3
import subprocess

HERE=pathlib.Path(__file__).resolve().parent
spec=importlib.util.spec_from_file_location('public_mcp', HERE.parent/'quality/public_mcp.py')
mcp=importlib.util.module_from_spec(spec); spec.loader.exec_module(mcp)
DECOY='SuperBizAgentFrontend/SuperBizAgentWidget.ts'
REAL='src/backend.ts'
QUERY='SuperBizAgent handle backend'
MARKER='RankHintPrivateMarkerNotForOutput'

def sha(p): return hashlib.sha256(pathlib.Path(p).read_bytes()).hexdigest()

def fixture(root):
    root.mkdir(); (root/'SuperBizAgentFrontend').mkdir(); (root/'src').mkdir()
    (root/DECOY).write_text('export function HandleBackend() { return 1; }\n')
    (root/REAL).write_text('export function HandleBackend() { return 2; }\n')
    (root/'go.mod').write_text('module example.com/SuperBizAgent\n\ngo 1.21\n')
    (root/'package.json').write_text('{"name":"@acme/superbizagent-web"}\n')

def run(bin, db, repo, env, log, *args):
    with log.open('ab') as err:
        return json.loads(subprocess.check_output([str(bin),'--db',str(db),'--repo',repo,*map(str,args)],env=env,stderr=err,timeout=60))

def explore(bin,root,db,repo,env,log,query=QUERY,retain=False):
    a=run(bin,db,repo,env,log,'explore',query,'--max-files','2','-j')
    with mcp.session([str(bin),'--db',str(db),'--repo',repo,'serve','--mcp','--tools','search,node,explore'],env,root,log) as (s,_,protocol):
        b=json.loads(s.tool('explore',{'query':query,'maxFiles':2}))
    assert protocol in ('2024-11-05','2025-11-25')
    keys=lambda v: [(n['repo'],n['filePath'],n['id'],n.get('entryEvidence')) for n in v['nodes']]
    assert keys(a)==keys(b) and a['revision']==b['revision'] and a['sourceBytes']==b['sourceBytes']
    if not retain: assert a['sourceBytes']==0
    assert MARKER not in json.dumps(a) and MARKER not in json.dumps(b)
    return a,keys(a)

def state(db,repo):
    with sqlite3.connect(db) as con:
        retained=con.execute('SELECT count(*) FROM file WHERE repo=? AND source IS NOT NULL',(repo,)).fetchone()[0]
        assert retained==0
        if not con.execute("SELECT 1 FROM sqlite_schema WHERE name='project_rank_hint' AND type='table'").fetchone(): return None
        return con.execute('SELECT revision,go_token,npm_token FROM project_rank_hint WHERE repo=?',(repo,)).fetchone()

def check(bin,old,out):
    out.mkdir(); root=out/'fixture'; fixture(root); db=out/'graph.sqlite'; log=out/'stderr.log'; env=os.environ.copy(); oldenv={**env,'LLVM_PROFILE_FILE':'/dev/null'}; repo='rank-repo'
    olddb=out/'old.sqlite'; run(old,olddb,repo,oldenv,log,'index',root)
    oa,ok=explore(old,root,olddb,repo,oldenv,log); assert ok[0][1]==DECOY and ok[1][1]==REAL and ok[0][3]==ok[1][3]=='multipleNameTerms'
    # Existing .73 archive is readable without writer migration; fallback until full publication.
    _,old_fallback=explore(bin,root,olddb,repo,env,log); assert old_fallback==ok
    run(bin,olddb,repo,env,log,'sync',root)
    _,upgraded=explore(bin,root,olddb,repo,env,log); assert upgraded[0][1]==REAL
    run(bin,db,repo,env,log,'index',root)
    a,k=explore(bin,root,db,repo,env,log); assert [v[1] for v in k[:2]]==[REAL,DECOY]; assert k[0][3]==k[1][3]=='multipleNameTerms'
    hints=state(db,repo); assert hints==(a['revision'],'superbizagent','superbizagentweb') and state(olddb,repo)==hints
    retained=out/'retained.sqlite'; run(bin,retained,repo,env,log,'index',root,'--store-source'); _,rk=explore(bin,root,retained,repo,env,log,retain=True); assert rk==k
    # Bare and explicit requests, including all-hint queries, do not gain a preference.
    for q in ['SuperBizAgent','HandleBackend',DECOY]:
        _,x=explore(old,root,olddb,repo,oldenv,log,q); _,y=explore(bin,root,db,repo,env,log,q); assert x==y, q
    # No query-time checkout reading: rename the source root, read the held archive, then restore it.
    moved=out/'hidden-fixture'; root.rename(moved)
    try:
        b=run(bin,db,repo,env,log,'explore',QUERY,'--max-files','2','-j'); assert b['nodes'][0]['filePath']==REAL and b['sourceBytes']==0
    finally: moved.rename(root)
    rows=[{'case':'old_and_new_no_retain','old':ok,'new':k,'revision':a['revision']}]
    def deny_scoped(case):
        before=run(bin,db,repo,env,log,'status')['revision']
        result=subprocess.run([str(bin),'--db',str(db),'--repo',repo,'sync',str(root),'--path',REAL],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=60)
        assert result.returncode!=0 and MARKER not in (result.stdout+result.stderr).decode(errors='replace'), (case,result.returncode)
        assert run(bin,db,repo,env,log,'status')['revision']==before,case
        rows.append({'case':case,'scoped_refused':True,'revision':before})
    deny_scoped('manifest_present')
    def reconcile(case, first, tokens, scoped=False):
        args=['sync',root]+(['--path',REAL] if scoped else [])
        result=run(bin,db,repo,env,log,*args)
        if scoped: assert result.get('published') is True and result['sourceChanges']['filesChecked']==1, result
        cur,ck=explore(bin,root,db,repo,env,log); assert ck[0][1]==first,(case,ck)
        h=state(db,repo)
        if tokens is None: assert h is None or h[1:]==(None,None), (case,h)
        else: assert h==(cur['revision'],*tokens),(case,h)
        fresh=out/(case+'.sqlite'); run(bin,fresh,repo,env,log,'index',root); f,fk=explore(bin,root,fresh,repo,env,log)
        assert ck==fk and cur['revision']==f['revision'] and state(fresh,repo)==h,case
        rows.append({'case':case,'first':first,'revision':cur['revision'],'hints':h})
    # Hold a prior SQLite read transaction while the writer atomically replaces hints.
    pinned=sqlite3.connect(db); pinned.execute('BEGIN'); oldhint=pinned.execute('SELECT revision,go_token,npm_token FROM project_rank_hint WHERE repo=?',(repo,)).fetchone()
    (root/'go.mod').write_text('module example.com/DifferentAgent\n'); (root/'package.json').write_text('{"name":"different-agent","scripts":{"test":"'+MARKER+'"}}\n')
    reconcile('rename',DECOY,('differentagent','differentagent'))
    assert pinned.execute('SELECT revision,go_token,npm_token FROM project_rank_hint WHERE repo=?',(repo,)).fetchone()==oldhint; pinned.close()
    (root/'go.mod').write_text('module example.com/SuperBizAgent\nmodule example.com/OtherAgent\n'); (root/'package.json').write_text('{"name":"SuperBizAgent","na\\u006de":"SuperBizAgent"}')
    reconcile('duplicate',DECOY,None)
    (root/'go.mod').write_text('module example.com/SuperBizAgent\n'); (root/'package.json').write_text('{"name":"@acme/superbizagent-web","scripts":{"test":"'+MARKER+'"}}')
    reconcile('restore',REAL,('superbizagent','superbizagentweb'))
    (root/'spannercg.json').write_text('{"exclude":["go.mod","package.json"]}')
    reconcile('excluded',DECOY,None)
    (root/'spannercg.json').unlink(); (root/'go.mod').unlink(); (root/'package.json').unlink()
    reconcile('absent',DECOY,None)
    # Safe absence-only source edit, same warm/fresh revision and no new hint.
    (root/REAL).write_text('export function HandleBackend() { return 3; }\n')
    reconcile('source_edit_absent',DECOY,None,scoped=True)
    (root/'go.mod').write_text('module example.com/SuperBizAgent\n'); deny_scoped('manifest_appears'); (root/'go.mod').unlink()
    (root/'.gitignore').write_text('nothing\n'); deny_scoped('ignore_policy_appears'); (root/'.gitignore').unlink()
    # A same-spelling sibling repository has its own claimed tokens but cannot leak into this repo.
    sibling=out/'sibling';fixture(sibling);run(bin,db,'sibling-repo',env,log,'index',sibling)
    x,k=explore(bin,root,db,repo,env,log); assert all(v[0]==repo for v in k) and k[0][1]==DECOY
    with sqlite3.connect(db) as con:
        for (src,) in con.execute('SELECT source FROM file WHERE source IS NOT NULL'):
            assert MARKER not in src
        for row in con.execute('SELECT go_token,npm_token FROM project_rank_hint'):
            assert all(v is None or MARKER not in v for v in row)
    assert MARKER not in log.read_text(errors='replace')
    receipt={'old_cli_sha256':sha(old),'candidate_cli_sha256':sha(bin),'no_retained_source':True,'rows':rows,'sibling_isolation':True,'logical_private_marker_absent':True}
    (out/'receipt.json').write_text(json.dumps(receipt,indent=2)+'\n'); print('rank-hints public checks',len(rows)+2)

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('binary',type=pathlib.Path);p.add_argument('old',type=pathlib.Path);p.add_argument('out',type=pathlib.Path);a=p.parse_args();check(a.binary.resolve(),a.old.resolve(),a.out.resolve())
