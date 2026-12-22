#!/usr/bin/env python3
"""Compare endpoint, edge kind and source location of the actual original Pinia test fixture."""
import argparse,hashlib,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
def rows(db,port):
    with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as conn:
        if port:
            files=[json.loads(d) for d, in conn.execute('select data from file')]
            nodes={n['id']:[f['path'],n['kind'],n['name'],n['startLine'],n['endLine']] for f in files for n in f['nodes']}
            return sorted([nodes[e['source']],e['kind'],nodes[e['target']],e['provenance'],e['line'],e['metadata']['via']] for f in files for e in f['edges'] if (e.get('metadata') or {}).get('synthesizedBy')=='pinia-store')
        q="""SELECT s.file_path,s.kind,s.name,s.start_line,s.end_line,e.kind,
           t.file_path,t.kind,t.name,t.start_line,t.end_line,e.provenance,e.line,json_extract(e.metadata,'$.via')
           FROM edges e JOIN nodes s ON s.id=e.source JOIN nodes t ON t.id=e.target
           WHERE json_extract(e.metadata,'$.synthesizedBy')='pinia-store'"""
        return sorted([list(r[:5]),r[5],list(r[6:11]),*r[11:]] for r in conn.execute(q))
def verify(up,b):
    assert subprocess.check_output(['git','-C',up,'rev-parse','HEAD'],text=True).strip()==PIN
    tool=Path(__file__).resolve().parents[1]/'quality/original_fixtures.cjs'
    samples=json.loads(subprocess.check_output(['node',tool,up]))
    case=next(s for s in samples if s['suite']=='pinia-store-synthesizer.test.ts' or 'pinia-store' in s['suite'])
    with tempfile.TemporaryDirectory() as work:
        w=Path(work);d=w/'sources';h=w/'home';d.mkdir();h.mkdir()
        for path,src in case['files'].items():f=d/path;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(src)
        env=dict(os.environ,HOME=str(h),XDG_CONFIG_HOME=str(h),SPANNERCG_NO_DAEMON='1',SPANNERCG_WORKERS='2',SPANNERCG_KERNEL='0')
        subprocess.run([b,'--db',w/'code.db','--repo','fixture','index',d],env=env,check=True,capture_output=True)
        subprocess.run(['node',up/'dist/bin/codegraph.js','index',d,'--quiet'],env=env,check=True,capture_output=True)
        original=rows(d/'.spannercg/spannercg.db',False);port=rows(w/'code.db',True)
        assert len(original)==3 and original==port, {'original':original,'rust':port}
        return {'upstream':PIN,'suite':case['suite'],'sourcesSHA256':{k:hashlib.sha256(v.encode()).hexdigest() for k,v in case['files'].items()},'equalFields':['source and destination (path, kind, name, lines)','edge kind','provenance','call line','via action'],'identicalRows':port}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('binary',type=Path);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
    a.output.write_text(json.dumps(verify(a.upstream.resolve(),a.binary.resolve()),indent=2)+'\n')
