#!/usr/bin/env python3
"""Compare actual upstream and Rust graphs on the original tests and a completed Vuex store."""
import argparse,hashlib,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
DIR=Path(__file__).resolve().parents[2]/'crates/indexer/tests/fixtures/frontend_stores'
def rows(db,port,label):
    with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as conn:
        if port:
            files=[json.loads(d) for d, in conn.execute('select data from file')]
            nodes={n['id']:[f['path'],n['kind'],n['name'],n['startLine'],n['endLine']] for f in files for n in f['nodes']}
            return sorted([nodes[e['source']],e['kind'],nodes[e['target']],e['provenance'],e['line'],e['metadata']['via']] for f in files for e in f['edges'] if (e.get('metadata') or {}).get('synthesizedBy')==label)
        q="""SELECT s.file_path,s.kind,s.name,s.start_line,s.end_line,e.kind,
           t.file_path,t.kind,t.name,t.start_line,t.end_line,e.provenance,e.line,json_extract(e.metadata,'$.via')
           FROM edges e JOIN nodes s ON s.id=e.source JOIN nodes t ON t.id=e.target
           WHERE json_extract(e.metadata,'$.synthesizedBy')=?"""
        return sorted([list(r[:5]),r[5],list(r[6:11]),*r[11:]] for r in conn.execute(q,(label,)))
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('binary',type=Path);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
    up=a.upstream.resolve();binary=a.binary.resolve()
    assert subprocess.check_output(['git','-C',up,'rev-parse','HEAD'],text=True).strip()==PIN
    result=[]
    for family,mode in [('rtk-query','original'),('vuex-dispatch','original'),('vuex-dispatch','completed-store')]:
        case=json.loads((DIR/(family+'.json')).read_text())
        if mode=='completed-store':
            case['store/index.js']="import {createStore} from 'vuex';\nimport unit from './modules/user';\nexport default createStore({modules:{user:unit}});\n"
        with tempfile.TemporaryDirectory() as work:
            w=Path(work);d=w/'sources';h=w/'home';d.mkdir();h.mkdir()
            for f,s in case.items():dst=d/f;dst.parent.mkdir(parents=True,exist_ok=True);dst.write_text(s)
            env=dict(os.environ,HOME=str(h),XDG_CONFIG_HOME=str(h),SPANNERCG_NO_DAEMON='1',SPANNERCG_KERNEL='0',SPANNERCG_WORKERS='2')
            subprocess.run([binary,'--db',w/'port.db','--repo','r','index',d],env=env,check=True,capture_output=True)
            subprocess.run(['node',up/'dist/bin/codegraph.js','index',d,'--quiet'],env=env,check=True,capture_output=True)
            original=rows(d/'.spannercg/spannercg.db',False,family);port=rows(w/'port.db',True,family)
            if mode=='original' and family=='vuex-dispatch':
                assert len(original)==2 and len(port)==1 and port[0] in original and port[0][0][2]=='login',(original,port)
            else:assert original==port and len(port)==(5 if family=='rtk-query' else 2),(original,port)
            result.append({'family':family,'case':mode,'fileSHA256':{k:hashlib.sha256(v.encode()).hexdigest() for k,v in case.items()},'original':original,'rust':port})
    a.output.write_text(json.dumps({'pinnedUpstream':PIN,'fields':['source(path,kind,name,lines)','edgeKind','target(path,kind,name,lines)','provenance','sourceLine','via'],'cases':result},indent=2)+'\n')
if __name__=='__main__':main()
