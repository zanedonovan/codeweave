#!/usr/bin/env python3
"""Actual R6 source-backed CLI/SDK publication and migration controls."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile

from fixtures import HERE,PIN,SOURCE_SHA,original,cases,sha,sha_bytes


def scip(path, source):
    def vi(n):
        b=bytearray()
        while n>=128:
            b.append((n&127)|128);n>>=7
        b.append(n)
        return b
    def fld(k,v):
        return vi(k*8+2)+vi(len(v))+v
    return fld(2,fld(1,path.encode())+fld(5,source.encode())+vi(6*8)+vi(1))


def measure(up,old,cli,probe,runtime_path,preflight):
    observed_runtime=json.loads(runtime_path.read_text())
    assert observed_runtime['source_sha256']==SOURCE_SHA
    assert observed_runtime['selector_sha256']==sha(HERE/'fixture.cjs')
    assert observed_runtime['generator_sha256']==sha(HERE/'fixtures.py')
    assert observed_runtime['driver_sha256']==sha(HERE/'runtime.py')
    options=cases(up)
    assert options.keys()==observed_runtime['observations'].keys()
    report=dict(upstream=PIN,source_sha256=SOURCE_SHA,driver_sha256=sha(Path(__file__)),
                fixture_selector_sha256=sha(HERE/'fixture.cjs'),generator_sha256=sha(HERE/'fixtures.py'),
                runtime_receipt_sha256=sha(runtime_path),old_cli_sha256=sha(old),cli_sha256=sha(cli),
                graph_sdk_sha256=sha(probe),preflight=preflight,snapshots={},compiler_coverage={},
                source_retention=False,scip_artifacts_synthetic_authority_controls=True)
    with tempfile.TemporaryDirectory() as d:
        w=Path(d); root=w/'sources'; root.mkdir(); db=w/'primary.db'; fresh=w/'fresh.db'
        env=dict(os.environ,LLVM_PROFILE_FILE=os.environ.get('LLVM_PROFILE_FILE',str(w/'%m.profraw')),
                 NO_COLOR='1',GIT_CONFIG_NOSYSTEM='1')
        def run(exe,*args,input=None):
            # Old measured binaries are witnesses, never current coverage producers.
            launch_env={**env,'LLVM_PROFILE_FILE':os.devnull} if exe==old else env
            p=subprocess.run([exe,*args],input=input,text=True,cwd=w,capture_output=True,env=launch_env,timeout=100)
            assert p.returncode==0,(args,p.stderr.splitlines()[-4:])
            return json.loads(p.stdout)
        def query(exe,archive,*args):
            return run(exe,'--db',archive,'--repo','r','--json',*args)
        def put(cfg):
            for p in root.glob('*.R'):
                if p.name not in cfg['files']:
                    p.unlink()
            for p,src in cfg['files'].items():
                assert p in ('svc.R','setup.R')
                (root/p).write_bytes(src.encode())
                assert sha(root/p)==sha_bytes(src.encode())
        def snapshot(archive):
            with sqlite3.connect(archive.resolve().as_uri()+'?mode=ro',uri=True)as c:
                assert not c.execute('SELECT 1 FROM file WHERE source IS NOT NULL').fetchone()
                files=[json.loads(s)for s, in c.execute('SELECT data FROM file ORDER BY path')]
                assert all(g.get('source')is None for g in files)
                repos=c.execute('SELECT id,revision FROM repo ORDER BY id').fetchall()
                virtual=c.execute('SELECT repo,src,dst,line,col FROM virtual_site ORDER BY 1,2,3,4,5').fetchall()
            def sort(rows):
                return sorted(rows,key=lambda row:json.dumps(row,sort_keys=True))
            for g in files:
                for key in ('nodes','edges','references'):
                    g[key]=sort(g.get(key,[]))
            return dict(repos=repos,files=files,virtual=virtual)
        def calls(exe,archive,cfg,expected,check_sdk):
            g=query(exe,archive,'callees','use')
            nodes={n['id']:n for n in g['nodes']}; caller=g['root']['id']
            relevant=[e for e in g['edges']if e['from']['id']==caller and e['kind']=='calls'
                      and nodes[e['to']['id']]['name']=='log']
            result=sorted((nodes[e['to']['id']]['qualifiedName'],e.get('semantics'),e.get('line'),e.get('column'))
                          for e in relevant)
            want=[]
            if expected:
                prefix=cfg['files']['svc.R'].split('lg$log',1)[0]
                want=[(cfg['display']+'::log','possible-virtual',prefix.count('\n')+1,
                       len(prefix.rsplit('\n',1)[-1].encode('utf-16-le'))//2)]
            assert result==want,(result,want)
            if check_sdk:
                sdk=run(probe,'callGraph',archive,'r',input=json.dumps({'id':caller,'depth':1}))
                by={n['id']:n for n in sdk['result']['nodes']}
                actual=sorted((by[e['target']]['qualifiedName'],e.get('semantics'),e.get('line'),e.get('column'))
                            for e in sdk['result']['edges']if e['source']==caller and e['kind']=='calls'
                            and by[e['target']]['name']=='log')
                assert actual==result and sdk['revision']==g['revision'],(actual,result)
                for e in relevant:
                    reverse=query(exe,archive,'callers',e['to']['id'])
                    assert any(x['from']==e['from'] and x['to']==e['to'] and x['line']==e['line']
                               and x['column']==e['column'] and x.get('semantics')==e.get('semantics')
                               for x in reverse['edges'])
            return result
        def compare(label,cfg,mode='sync',archive=db,expected=None):
            expected=cfg['link']if expected is None else expected
            reply=query(cli,archive,mode,root)
            graph=snapshot(archive)
            if fresh.exists():
                fresh.unlink()
            query(cli,fresh,'index',root)
            assert snapshot(fresh)==graph,label
            result=calls(cli,archive,cfg,expected,True)
            report['snapshots'][label]=dict(graph_sha256=sha_bytes(json.dumps(graph,sort_keys=True).encode()),
                                           files_extracted=reply['extracted'],reused=reply['reused'],
                                           published=reply['published'],calls=result)
            return graph
        original_cfg=options['original']
        put(original_cfg)
        query(old,db,'index',root)
        report['old_original_calls']=calls(old,db,original_cfg,False,False)
        migration=query(cli,db,'sync',root)
        if preflight:
            if not migration['published']:
                db=w/'preflight.db'
                query(cli,db,'index',root)
        else:
            assert migration['published'],'derived epoch migration did not publish'
        report['migration_published']=migration['published']
        first=compare('original',original_cfg,archive=db)
        assert not report['snapshots']['original']['published']
        for label,cfg in options.items():
            assert observed_runtime['observations'][label]['fixture_sha256']=={p:sha_bytes(s.encode())for p,s in cfg['files'].items()}
            if label=='original':
                continue
            put(cfg)
            compare(label,cfg,archive=db)
            put(original_cfg)
            assert compare(label+'-restored',original_cfg,archive=db)==first,label
        # A compiler-owned document takes precedence even though the same
        # raw source continues to be a valid R6 local receiver shape.
        doc=w/'source.scip';doc.write_bytes(scip('svc.R',original_cfg['files']['svc.R']))
        r=query(cli,db,'sync',root,'--scip',doc)
        assert r['scip']['coveredFiles']==1
        report['compiler_coverage']['source']=dict(artifact_sha256=sha(doc),calls=calls(cli,db,original_cfg,False,True))
        r=query(cli,db,'sync',root,'--no-scip-guard')
        assert r['published']
        assert compare('compiler_removed_restored',original_cfg,archive=db)==first
        # Covered competing R source remains in the project-wide binding
        # census, even though no heuristic source edges are applied for it.
        cfg=options['duplicate_generator'];put(cfg)
        artifact=w/'competitor.scip';artifact.write_bytes(scip('setup.R',cfg['files']['setup.R']))
        other_db=w/'covered-competitor.db'
        r=query(cli,other_db,'index',root,'--scip',artifact)
        assert r['scip']['coveredFiles']==1
        report['compiler_coverage']['competitor']=dict(artifact_sha256=sha(artifact),calls=calls(cli,other_db,cfg,False,True))
    return report


if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__)
    for k in ('upstream','old','cli','probe','runtime','output'):
        a.add_argument(k,type=Path)
    a.add_argument('--preflight',action='store_true')
    p=a.parse_args()
    d=measure(*(getattr(p,k).resolve()for k in ('upstream','old','cli','probe','runtime')),p.preflight)
    p.output.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n')
    print(f"{len(d['snapshots'])} actual warm/fresh CLI/SDK snapshots; {len(d['compiler_coverage'])} SCIP controls")
