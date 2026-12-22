#!/usr/bin/env python3
"""Compare Django/Flask outgoing routes including ranges, using the original fixture bytes."""
import argparse,hashlib,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
def pairs(db,rust):
    with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as c:
        a,b=('node','path') if rust else ('nodes','file_path')
        cols='src,dst,kind' if rust else 'source,target,kind'
        nodes={row[0]:row[1:] for row in c.execute(f'SELECT id,{b},kind,name,start_line,end_line FROM {a}')}
        return sorted([nodes[s],k,nodes[t]] for s,t,k in c.execute(f'SELECT {cols} FROM '+('edge' if rust else 'edges')) if nodes[s][1]=='route' and k in ('references','imports'))
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('upstream',type=Path);p.add_argument('binary',type=Path);p.add_argument('output',type=Path);a=p.parse_args();up=a.upstream.resolve();b=a.binary.resolve();assert subprocess.check_output(['git','-C',up,'rev-parse','HEAD'],text=True).strip()==PIN
    inputs=json.loads(subprocess.check_output(['node',Path(__file__).resolve().parents[1]/'quality/original_fixtures.cjs',up,'--framework-integration']));data={'upstreamRevision':PIN,'scope':'Natural path/kind/name/declaration lines on both endpoints and edge kind; literal source from two upstream tests. Not runtime registration, other dependencies, or population parity.','cases':[]}
    for entry in inputs:
        key=entry['test'];n={'creates a route->view edge from urls.py to view class':1,'resolves stacked routes across @login_required to a view named after a builtin (index)':2}.get(key)
        if not n:continue
        with tempfile.TemporaryDirectory() as w:
            w=Path(w);d=w/'project';d.mkdir();home=w/'home';home.mkdir();env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home),SPANNERCG_NO_DAEMON='1',SPANNERCG_KERNEL='0',SPANNERCG_WORKERS='1');files=entry['files']
            for k,v in files.items(): dest=d/k;dest.parent.mkdir(exist_ok=True,parents=True);dest.write_text(v)
            db=w/'rust.sqlite';subprocess.run([b,'--db',db,'--repo','r','index',d],env=env,capture_output=True,check=True);subprocess.run(['node',up/'dist/bin/codegraph.js','index',d,'--quiet'],env=env,capture_output=True,check=True)
            actual=pairs(db,True);original=pairs(d/'.spannercg/spannercg.db',False);data['cases'].append(dict(test=key,files={k:hashlib.sha256(v.encode()).hexdigest() for k,v in files.items()},original=original,rust=actual,equal=actual==original));assert len(original)==n
    a.output.write_text(json.dumps(data,indent=2)+'\n');assert len(data['cases'])==2 and all(r['equal'] for r in data['cases'])
