#!/usr/bin/env python3
"""Measure HOC declaration kinds, graph sites and public callers/impact on original files."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
PIN = "0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
DEPS = '{"dependencies":{"react":"^18.0.0"}}'
BOUND = {"Button","Boxed","Wrapped"}
UNBOUND = {"Bare","Card","Named","Rewrapped"}

def file_hash(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def run(cmd,env):
    p=subprocess.run(cmd,env=env,capture_output=True,timeout=120)
    if p.returncode:raise RuntimeError(f'{cmd}: {p.stderr.decode()[-1500:]}')
    return p.stdout

def originals(up,env):
    assert run(['git','-C',up,'rev-parse','HEAD'],env).decode().strip()==PIN
    hoc=up/'__tests__/react-hoc-component.test.ts'
    assert f'''fs.writeFileSync(path.join(dir, 'package.json'), '{DEPS}')''' in hoc.read_text()
    found={}
    for flag in ['--native-and-app','--framework-integration']:
        cases=json.loads(run(['node',ROOT/'verification/quality/original_fixtures.cjs',up,flag],env))
        for c in cases:
            if c['suite']=='react-hoc-component.test.ts':
                found[c['test']]={**c['files'],'package.json':DEPS}
            elif c['test'].startswith('indexes <Route element='):found[c['test']]=c['files']
    assert len(found)==5
    assert found==json.loads((ROOT/'crates/indexer/tests/fixtures/jsx_render/original.json').read_text())
    inputs={k.split()[0]:v for k,v in found.items()}
    inputs['corrected']={**inputs['classifies'],'ui.tsx':"import {memo,forwardRef} from 'react';\n"+inputs['classifies']['ui.tsx']}
    return inputs

def summaries(db,native):
    with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as conn:
        if native:
            nodes={r[0]:(r[1],r[2],r[3]) for r in conn.execute('select id,name,kind,path from node')}
            edges=[(e['source'],e['target'],e['kind'],e.get('line'),e.get('column'),(e.get('metadata') or {}).get('synthesizedBy')) for data, in conn.execute('select data from file') for e in json.loads(data)['edges']]
        else:
            nodes={r[0]:(r[1],r[2],r[3]) for r in conn.execute('select id,name,kind,file_path from nodes')}
            edges=list(conn.execute("select source,target,kind,line,col,json_extract(metadata,'$.synthesizedBy') from edges"))
    out=[]
    for src,dst,k,l,c,tag in edges:
        if src in nodes and dst in nodes:
            out.append((nodes[src][0],nodes[dst][0],k,l,c,tag))
    return list(nodes.values()),out

def declared(obj):
    if isinstance(obj,dict):
        if isinstance(obj.get('name'),str):yield obj['name']
        for v in obj.values():yield from declared(v)
    elif isinstance(obj,list):
        for v in obj:yield from declared(v)

def observe(scenario, files, mode, cli, here, env):
    native=mode!='upstream';tree=here/'src';tree.mkdir(parents=True)
    for path,s in files.items():(tree/path).write_text(s)
    db=here/'graph.sqlite' if native else tree/'.spannercg/spannercg.db'
    cmd=[str(cli),'--db',str(db),'--repo','r'] if native else ['node',str(cli)]
    run([*cmd,'index',str(tree)]+([] if native else ['--quiet']),env)
    ns,es=summaries(db,native)
    ks=lambda k:sorted(n for n,kind,_ in ns if kind==k)
    out={}
    if scenario in ('classifies','corrected','does'):
        out={'component':ks('component'),'constant':ks('constant')}
    elif scenario=='captures':
        out={'component':ks('component'),'edges':[list(r) for r in es if r[:3]==('Widget','useThing','calls')]}
    else:
        child,owner=('Button','Page') if scenario=='emits' else ('Home','AppRoutes')
        out['childKind']=sorted(k for n,k,p in ns if n==child)
        out['ownerEdges']=[list(r) for r in es if r[:2]==(owner,child)]
        if scenario=='indexes':out['fromRoute']=[list(r) for r in es if r[:2]==('/home',child)]
        for t in ['callers','impact']:
            result=json.loads(run([*cmd,t,child,*([] if native else ['-p',str(tree)]),'--json'],env))
            out[t]=owner in set(declared(result))
    return out

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for key in ['upstream','previous','candidate','out']:parser.add_argument(key,type=Path)
    a=parser.parse_args()
    with tempfile.TemporaryDirectory() as d:
        base=Path(d);home=base/'home';home.mkdir()
        env={**os.environ,'HOME':str(home),'XDG_CONFIG_HOME':str(home),'SPANNERCG_KERNEL':'0','SPANNERCG_NO_DAEMON':'1','SPANNERCG_NO_WATCH':'1','SPANNERCG_WORKERS':'1'}
        up,old,new=a.upstream.resolve(),a.previous.resolve(),a.candidate.resolve()
        inputs=originals(up,env)
        rows={}
        for scenario,files in inputs.items():
            rows[scenario]={mode:observe(scenario,files,mode,cli,base/scenario/mode,env)
                for mode,cli in [('upstream',up/'dist/bin/codegraph.js'),('previous',old),('candidate',new)]}
        checks={}
        def check(name,value):checks[name]=bool(value)
        for t in ['callers','impact']:
            for name in ['emits','indexes']:
                check(f'{name}-{t}',rows[name]['candidate'][t])
        for name in ['emits','indexes']:
            es=rows[name]['candidate']['ownerEdges']
            check(name+'-one-typed-render',len(es)==1 and es[0][2]=='references' and es[0][5]=='jsx-render')
        for side in ['upstream','candidate']:
            r=rows['indexes'][side]
            check(side+'-literal-route',r['childKind']==['function'] and bool(r['fromRoute']))
            check(side+'-literal-hoc-body',rows['captures'][side]['component']==['Widget'] and any(e[2]=='calls' for e in rows['captures'][side]['edges']))
            check(side+'-literal-noncomponents',not rows['does'][side]['component'] and set(rows['does'][side]['constant'])=={'Config','Client','Styles','Total','Theme','cache'})
            check(side+'-corrected-input-components',set(rows['corrected'][side]['component'])==BOUND|UNBOUND and not rows['corrected'][side]['constant'])
        check('candidate-source-bound-only',set(rows['classifies']['candidate']['component'])==BOUND and set(rows['classifies']['candidate']['constant'])==UNBOUND)
        check('exposes-known-upstream-overclassification',set(rows['classifies']['upstream']['component'])==BOUND|UNBOUND)
        check('exposes-known-previous-miss',not rows['emits']['previous']['ownerEdges'] and not rows['emits']['previous']['callers'])
        obj={'upstream':PIN,'binary_sha256':{'previous':file_hash(old),'candidate':file_hash(new)},'original_fixture_sha256':file_hash(ROOT/'crates/indexer/tests/fixtures/jsx_render/original.json'),'scope':'Four complete literal HOC input sets plus original JSX Router; corrected is an explicitly amended sixth input. Typed stored references are navigable, not actual function invocation. Upstream marks four unbound wrappers as components; deliberately not reproduced. Rows are (source,target,relation,1-based line,0-based UTF-16 column,synthesizedBy). No fixture application executed.','scenarios':rows,'checks':checks}
        a.out.write_text(json.dumps(obj,indent=2)+'\n')
        failed=[k for k,v in checks.items() if not v]
        print(len(checks)-len(failed),'/',len(checks),'failed:',failed)
        return bool(failed)
if __name__=='__main__':raise SystemExit(main())
