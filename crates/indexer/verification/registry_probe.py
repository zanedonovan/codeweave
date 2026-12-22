#!/usr/bin/env python3
"""Compare typed dispatch edges on MIT upstream object-registry and closure-collection fixtures, including Redux thunk chains."""
import argparse, hashlib, json, os, shutil, sqlite3, subprocess, tempfile
from pathlib import Path
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
FIX=Path(__file__).resolve().parents[1]/"tests/registry_fixtures"
CASES={"object-registry":["manager.ts","commands.ts","static.ts"],"closure-collection":["DataRequest.swift","Request.swift","queue.js"],"redux-thunk":["thunks.ts"],"spring-event":["shop/"+f+".java" for f in ["OrderEvents","OrderService","ShippingListener","AuditListener","TxListener","LegacyListener"]]}
def tagged(path,rust,fam):
    with sqlite3.connect(path.resolve().as_uri()+'?mode=ro',uri=True) as db:
        ns={row[0]:row[1:] for row in db.execute('SELECT id,path,kind,name,start_line,end_line FROM node' if rust else
                                                   'SELECT id,file_path,kind,name,start_line,end_line FROM nodes')}
        edges=([e for (doc,) in db.execute('SELECT data FROM file') for e in json.loads(doc).get('edges',[])] if rust else
                [dict(source=s,target=t,kind=k,line=l,metadata=json.loads(m or '{}')) for s,t,k,l,m in db.execute('SELECT source,target,kind,line,metadata FROM edges')])
        out=set()
        for e in edges:
            m=e.get('metadata') or {}
            if m.get('synthesizedBy')==fam:
                out.add((ns[e['source']],e['kind'],ns[e['target']],m.get('registeredAt'),m.get('field') or m.get('via')))
        return out
def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--binary',type=Path,required=True);parser.add_argument('--upstream',type=Path,required=True);parser.add_argument('--output',type=Path,required=True);parser.add_argument('--family',choices=CASES);a=parser.parse_args()
    up=a.upstream.resolve();binary=a.binary.resolve()
    assert subprocess.check_output(['git','-C',str(up),'rev-parse','HEAD'],text=True).strip()==PIN
    result={'upstream':PIN,'binary_sha256':hashlib.file_digest(binary.open('rb'),'sha256').hexdigest(),'scope':'Selected original source fixtures only. Compare tagged exact natural endpoints (file/kind/name/start/end), edge kind, registration path/line and dispatch metadata field/via. This is not semantic completeness.','suites':{}}
    for fam,files in CASES.items():
        if a.family and a.family!=fam:continue
        with tempfile.TemporaryDirectory() as work:
            w=Path(work);d=w/'src';d.mkdir();home=w/'home';home.mkdir()
            for f in files:
                (d/f).parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(FIX/f,d/f)
            if fam=="redux-thunk":(d/"package.json").write_text(json.dumps({"name":"app","dependencies":{"@reduxjs/toolkit":"^2"}}))
            env=dict(PATH=os.environ['PATH'],HOME=str(home),XDG_CONFIG_HOME=str(home),SPANNERCG_NO_DAEMON='1',SPANNERCG_KERNEL='0',SPANNERCG_WORKERS='1')
            subprocess.run([binary,'--db',w/'local.sqlite','--repo','r','index',d],capture_output=True,check=True,env=env,timeout=60)
            subprocess.run(['node',up/'dist/bin/codegraph.js','index',d,'--quiet'],capture_output=True,check=True,env=env,timeout=60)
            expected=tagged(d/'.spannercg/spannercg.db',False,fam);got=tagged(w/'local.sqlite',True,fam)
            result['suites'][fam]={'reference':len(expected),'matching':len(expected&got),'extra':len(got-expected),'missing':sorted(expected-got),'edges':sorted(got)}
    a.output.write_text(json.dumps(result,indent=2)+'\n')
    assert all(v['reference']>0 and v['matching']==v['reference'] and not v['extra'] for v in result['suites'].values())
if __name__=='__main__':main()
