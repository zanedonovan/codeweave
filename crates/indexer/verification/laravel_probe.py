#!/usr/bin/env python3
"""Compare original Laravel input (including loop-generated files) and the static eight-file subset."""
import argparse, hashlib, json, os, shutil, subprocess, tempfile
from pathlib import Path
from registry_probe import PIN, tagged

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary',type=Path,required=True)
    parser.add_argument('--upstream',type=Path,required=True)
    parser.add_argument('--output',type=Path,required=True)
    a=parser.parse_args(); binary=a.binary.resolve(); original=a.upstream.resolve()
    assert subprocess.check_output(['git','-C',original,'rev-parse','HEAD'],text=True).strip()==PIN
    fx=Path(__file__).resolve().parents[1]/'tests/laravel_fixture'
    out={'upstream':PIN,'binary_sha256':hashlib.file_digest(binary.open('rb'),'sha256').hexdigest(),
         'scope':'Original PHP fixture and its reduced static-only variant. Exact natural endpoints, kind, site and via for Laravel-tagged edges. No framework boot or assertions about runtime registration.', 'modes':{}}
    for mode in ('full','no-event-definitions'):
        with tempfile.TemporaryDirectory() as k:
            w=Path(k);base=w/'source';base.mkdir();home=w/'home';home.mkdir()
            env=dict(PATH=os.environ['PATH'],HOME=str(home),XDG_CONFIG_HOME=str(home),
                     SPANNERCG_NO_DAEMON='1',SPANNERCG_KERNEL='0',SPANNERCG_WORKERS='1')
            sources={}
            for f in sorted(fx.rglob('*.php')):
                rel=f.relative_to(fx)
                if mode!='full' and 'Events' in rel.parts:continue
                dst=base/rel;dst.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(f,dst);sources[str(rel)]=hashlib.sha256(f.read_bytes()).hexdigest()
            subprocess.run([binary,'--db',w/'local.sqlite','--repo','r','index',base],env=env,capture_output=True,timeout=60,check=True)
            subprocess.run(['node',original/'dist/bin/codegraph.js','index',base,'--quiet'],env=env,capture_output=True,timeout=60,check=True)
            ours=tagged(w/'local.sqlite',True,'laravel-event'); upstream=tagged(base/'.spannercg/spannercg.db',False,'laravel-event')
            out['modes'][mode]={'files':sources,'reference':len(upstream),'matching':len(ours&upstream),'extras':len(ours-upstream),'missing':sorted(upstream-ours),'edges':sorted(ours)}
    a.output.write_text(json.dumps(out,indent=2)+'\n')
    assert all(v['reference']==v['matching']==6 and v['extras']==0 for v in out['modes'].values()),out['modes']

if __name__=='__main__':main()
