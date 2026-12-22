#!/usr/bin/env python3
"""Compare inert framework fixtures on the actual upstream and/or Rust executable."""
import argparse, json, os, sqlite3, subprocess, tempfile
from pathlib import Path
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
FAMILIES={"sidekiq-dispatch","nix-option-path"}
def read(port,db):
    with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as conn:
        if port:
            files=[json.loads(data) for data, in conn.execute('select data from file')]
            nodes={n['id']:(f['path'],n['name']) for f in files for n in f['nodes']}
            edges=[(nodes[e['source']],nodes[e['target']],e['kind'],e['provenance'],e['metadata']) for f in files for e in f['edges']]
        else:
            edges=[((s,n),(t,k),kind,provenance,json.loads(m or 'null')) for s,n,t,k,kind,provenance,m in conn.execute('select s.file_path,s.name,t.file_path,t.name,e.kind,e.provenance,e.metadata from edges e join nodes s on s.id=e.source join nodes t on t.id=e.target')]
        return sorted([*src,*dst,kind,prov,meta.get('via',meta.get('optionPath'))] for src,dst,kind,prov,meta in edges if isinstance(meta,dict) and meta.get('synthesizedBy') in FAMILIES)
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--upstream',type=Path);p.add_argument('--binary',type=Path);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
    root=Path(__file__).resolve().parents[2]
    fixtures=json.loads((root/'crates/indexer/tests/fixtures/sidekiq_nix.json').read_text())
    with tempfile.TemporaryDirectory() as work:
        w=Path(work);d=w/'sources';d.mkdir();h=w/'home';h.mkdir()
        for path,src in fixtures.items():
            f=d/path;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(src)
        env=dict(os.environ,HOME=str(h),XDG_CONFIG_HOME=str(h),SPANNERCG_NO_DAEMON='1',SPANNERCG_WORKERS='2',SPANNERCG_KERNEL='0')
        results={}
        if a.binary:
            subprocess.run([a.binary.resolve(),'--db',w/'code.db','--repo','billing','index',d],env=env,check=True,capture_output=True)
            results['rust']=read(True,w/'code.db')
        if a.upstream:
            up=a.upstream.resolve();assert subprocess.check_output(['git','-C',up,'rev-parse','HEAD'],text=True).strip()==PIN
            subprocess.run(['node',up/'dist/bin/codegraph.js','index',d,'--quiet'],env=env,check=True,capture_output=True)
            results['upstream']=read(False,d/'.spannercg/spannercg.db')
        if not results: raise ValueError('pass --binary, --upstream or both')
        a.output.write_text(json.dumps({'pinnedUpstream':PIN,'fixtures':len(fixtures),'key':['caller path','caller','target path','target','kind','provenance','via / optionPath'],'edges':results},indent=2)+'\n')
if __name__=='__main__':main()
