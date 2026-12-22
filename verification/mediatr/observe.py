#!/usr/bin/env python3
"""Compare real MediatR results to the pinned reference, including its non-ISender method."""
import argparse, hashlib, importlib.util, json, os, subprocess, sys, tempfile
from pathlib import Path
sys.dont_write_bytecode=True
here=Path(__file__).resolve().parent
spec=importlib.util.spec_from_file_location("matching_row_projections",here.parent/"frontend_stores"/"observe.py")
common=importlib.util.module_from_spec(spec);spec.loader.exec_module(common)
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('binary',type=Path);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
    up=a.upstream.resolve();binary=a.binary.resolve()
    assert subprocess.check_output(['git','-C',up,'rev-parse','HEAD'],text=True).strip()==common.PIN
    fixtures=here.parents[1]/'crates/indexer/tests/fixtures/mediatr';result=[]
    for mode in ('original','typed-receiver','no-mediator'):
        files=json.loads((fixtures/('clean.json' if mode=='no-mediator' else 'original.json')).read_text())
        if mode=='typed-receiver':files['ThingsController.cs']=files['ThingsController.cs'].replace('ISender','IMediator')
        with tempfile.TemporaryDirectory() as work:
            w=Path(work);d=w/'sources';h=w/'home';d.mkdir();h.mkdir()
            for f,s in files.items():(d/f).write_text(s)
            env=dict(os.environ,HOME=str(h),XDG_CONFIG_HOME=str(h),SPANNERCG_NO_DAEMON='1',SPANNERCG_KERNEL='0',SPANNERCG_WORKERS='2')
            subprocess.run([binary,'--db',w/'port.db','--repo','r','index',d],env=env,check=True,capture_output=True)
            subprocess.run(['node',up/'dist/bin/codegraph.js','index',d,'--quiet'],env=env,check=True,capture_output=True)
            old=common.rows(d/'.spannercg/spannercg.db',False,'mediatr-dispatch');new=common.rows(w/'port.db',True,'mediatr-dispatch')
            if mode=='original':assert len(old)==4 and new==[r for r in old if r[0][2]!='Notify'],(old,new)
            else:assert old==new and len(new)==(4 if mode=='typed-receiver' else 0),(old,new)
            result.append({'case':mode,'fileSHA256':{k:hashlib.sha256(v.encode()).hexdigest() for k,v in files.items()},'original':old,'rust':new})
    a.output.write_text(json.dumps({'pinnedUpstream':common.PIN,'fields':['source(path,kind,name,lines)','edgeKind','target(path,kind,name,lines)','provenance','sourceLine','via'],'cases':result},indent=2)+'\n')
if __name__=='__main__':main()
