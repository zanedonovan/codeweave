#!/usr/bin/env python3
"""Actual Swift compiler-bound CLI/SQLite/SDK graph freshness and authority controls."""
import argparse,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
from fixtures import *
def scip(path,source):
    def vi(n):
        b=bytearray()
        while n>=128:b.append((n&127)|128); n>>=7
        b.append(n);return b
    def fld(k,v):return vi(k*8+2)+vi(len(v))+v
    return fld(2,fld(1,path.encode())+fld(5,source.encode())+vi(6*8)+vi(1))
def measure(up,old,cli,probe,compiler_path,preflight):
    compiler=json.loads(compiler_path.read_text()); variants=cases(up)
    assert compiler['source_sha256']==SOURCE_SHA and compiler['fixture_sha256']==ORIGINAL_SHA and compiler['selector_sha256']==sha(HERE/'fixture.cjs') and compiler['generator_sha256']==sha(HERE/'fixtures.py') and compiler['driver_sha256']==sha(HERE/'compiler.py')
    assert variants.keys()==compiler['cases'].keys()
    result=dict(upstream=PIN,source_sha256=SOURCE_SHA,fixture_sha256=ORIGINAL_SHA,selector_sha256=sha(HERE/'fixture.cjs'),generator_sha256=sha(HERE/'fixtures.py'),driver_sha256=sha(Path(__file__)),compiler_receipt_sha256=sha(compiler_path),old_cli_sha256=sha(old),cli_sha256=sha(cli),graph_sdk_sha256=sha(probe),preflight=preflight,snapshots={},compiler_coverage={},source_retention=False,synthetic_scip_authority_controls=True)
    with tempfile.TemporaryDirectory() as d:
        w=Path(d); root=w/'sources';root.mkdir();db=w/'main.db';fresh=w/'fresh.db';env=dict(os.environ,LLVM_PROFILE_FILE=os.environ.get('LLVM_PROFILE_FILE',str(w/'%m-%p.profraw')),NO_COLOR='1',GIT_CONFIG_NOSYSTEM='1')
        def command(exe,*args,input=None):
            # Historical exact binary is a comparison subject, not a current
            # external coverage producer. All current execution flags stay unchanged.
            child_env=env if exe!=old else {**env,'LLVM_PROFILE_FILE':os.devnull}
            return subprocess.run([exe,*args],input=input,text=True,cwd=w,capture_output=True,env=child_env,timeout=100)
        def run(exe,*args,input=None):
            p=command(exe,*args,input=input);assert p.returncode==0,(args,p.stderr.splitlines()[-3:]);return json.loads(p.stdout)
        def query(exe,archive,*args):return run(exe,'--db',archive,'--repo','swift','--json',*args)
        def put(cfg):
            files=cfg['files']
            for p in root.glob('*.swift'):
                if p.name not in files:p.unlink()
            for k,src in files.items():
                assert k in ('svc.swift','other.swift');(root/k).write_bytes(src.encode());assert sha(root/k)==sha_bytes(src.encode())
        def snapshot(archive):
            with sqlite3.connect(archive.resolve().as_uri()+'?mode=ro',uri=True)as c:
                assert not c.execute('SELECT 1 FROM file WHERE source IS NOT NULL').fetchone()
                files=[json.loads(s)for s, in c.execute('SELECT data FROM file ORDER BY path')]; assert all(f.get('source')is None for f in files)
                repos=c.execute('SELECT id,revision FROM repo ORDER BY id').fetchall();virtual=c.execute('SELECT repo,src,dst,line,col FROM virtual_site ORDER BY 1,2,3,4,5').fetchall()
            for f in files:
                for key in ('nodes','edges','references'): f[key]=sorted(f.get(key,[]),key=lambda row:json.dumps(row,sort_keys=True))
            return dict(repos=repos,files=files,virtual=virtual)
        def calls(exe,archive,cfg,expected,check_sdk):
            g=query(exe,archive,'callees','use','--file','svc.swift');caller=g['root']['id'];nodes={n['id']:n for n in g['nodes']}
            edges=[e for e in g['edges']if e['from']['id']==caller and e['kind']=='calls' and nodes[e['to']['id']]['kind']=='method']
            actual=sorted((nodes[e['to']['id']]['qualifiedName'],e.get('semantics'),e.get('line'),e.get('column'))for e in edges)
            want=[]
            if expected:
                prefix=cfg['files']['svc.swift'].split('lg.log',1)[0];want=[(expected+'::log','possible-virtual',prefix.count('\n')+1,len(prefix.rsplit('\n',1)[-1].encode('utf-16-le'))//2)]
            assert actual==want,(actual,want)
            if check_sdk:
                sdk=run(probe,'callGraph',archive,'swift',input=json.dumps({'id':caller,'depth':1}));by={n['id']:n for n in sdk['result']['nodes']}
                actual_sdk=sorted((by[e['target']]['qualifiedName'],e.get('semantics'),e.get('line'),e.get('column')) for e in sdk['result']['edges']if e['source']==caller and e['kind']=='calls' and by[e['target']]['kind']=='method')
                assert actual_sdk==actual and sdk['revision']==g['revision']
                data=snapshot(archive);f=next(f for f in data['files']if f['path']=='svc.swift');raw=[e for e in f['edges']if (e.get('metadata')or{}).get('basis')=='swift-local-immutable-receiver']
                assert len(raw)==len(want) and all(e['metadata']['runtimeVerified']is False and e['metadata']['dispatch']=='possible-virtual' and e['source']==caller for e in raw)
                for e in edges:
                    reverse=query(exe,archive,'callers',e['to']['id']);assert any(x['from']==e['from'] and x['to']==e['to'] and x['line']==e['line'] and x['column']==e['column'] and x.get('semantics')==e.get('semantics')for x in reverse['edges'])
            return actual
        def compare(label,cfg,archive=db):
            reply=query(cli,archive,'sync',root);g=snapshot(archive)
            fresh.unlink(missing_ok=True);query(cli,fresh,'index',root);assert snapshot(fresh)==g,label
            c=calls(cli,archive,cfg,cfg['link'],True);result['snapshots'][label]=dict(graph_sha256=sha_bytes(json.dumps(g,sort_keys=True).encode()),files_extracted=reply['extracted'],reused=reply['reused'],published=reply['published'],calls=c)
            return g
        base=variants['original'];put(base);query(old,db,'index',root);result['old_original_calls']=calls(old,db,base,None,False)
        migration=query(cli,db,'sync',root)
        if preflight and not migration['published']:
            db=w/'preflight.db';query(cli,db,'index',root)
        elif not preflight:assert migration['published'],'derived epoch migration did not publish'
        result['migration_published']=migration['published']
        first=compare('original',base,db);assert not result['snapshots']['original']['published']
        for label,cfg in variants.items():
            assert compiler['cases'][label]['inputs_sha256']=={p:sha_bytes(s.encode())for p,s in cfg['files'].items()}
            if label=='original':continue
            put(cfg);compare(label,cfg,db);put(base);assert compare(label+'-restored',base,db)==first,label
        # Fatal malformed source must not publish a modified or guessed graph.
        (root/'other.swift').write_text('class Broken {');p=command(cli,'--db',db,'--repo','swift','--json','sync',root);assert p.returncode!=0 and snapshot(db)==first; (root/'other.swift').unlink();result['malformed_rollback']=True
        artifact=w/'source.scip';artifact.write_bytes(scip('svc.swift',base['files']['svc.swift']));r=query(cli,db,'sync',root,'--scip',artifact);assert r['scip']['coveredFiles']==1
        result['compiler_coverage']['source']=dict(artifact_sha256=sha(artifact),calls=calls(cli,db,base,None,True));r=query(cli,db,'sync',root,'--no-scip-guard');assert r['published'];assert compare('compiler_removed_restored',base,db)==first
        cfg=variants['other_file_extension'];put(cfg);artifact=w/'competitor.scip';artifact.write_bytes(scip('other.swift',cfg['files']['other.swift']));other_db=w/'covered-competitor.db';r=query(cli,other_db,'index',root,'--scip',artifact);assert r['scip']['coveredFiles']==1
        result['compiler_coverage']['competitor']=dict(artifact_sha256=sha(artifact),calls=calls(cli,other_db,cfg,None,True))
    return result
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__)
    for k in ('upstream','old','cli','probe','compiler','output'):a.add_argument(k,type=Path)
    a.add_argument('--preflight',action='store_true');p=a.parse_args();d=measure(*(getattr(p,k).resolve()for k in ('upstream','old','cli','probe','compiler')),p.preflight);p.output.write_text(json.dumps(d,indent=2)+'\n');print(f"{len(d['snapshots'])} actual warm/fresh snapshots; {len(d['compiler_coverage'])} SCIP authority controls")
