#!/usr/bin/env python3
"""Check one alleged Go call with the offline Go compiler and both native CLI graphs."""
import argparse, hashlib, json, os, re, sqlite3, subprocess, tempfile
from pathlib import Path
PIN = '0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
LABEL = 'resolves an args chain and a multi-return factory'
BAD = 'func caller() { With(Config{}).Build() }'
GOOD = 'func caller() { f, err := With(Config{}); if err == nil { f.Build() } }'

def graph(db,port):
    qr = ('select a.path,a.kind,a.name,a.start_line,b.path,b.kind,b.name,b.start_line,e.kind,e.line from edge e join node a on a.id=e.src join node b on b.id=e.dst' if port else
          'select a.file_path,a.kind,a.name,a.start_line,b.file_path,b.kind,b.name,b.start_line,e.kind,e.line from edges e join nodes a on a.id=e.source join nodes b on b.id=e.target')
    with sqlite3.connect(db.resolve().as_uri()+'?mode=ro', uri=True) as conn:
        return sorted([list(r) for r in conn.execute(qr) if r[2]=='caller' and r[6]=='Build' and r[8]=='calls'])

def go_check(up,binary):
    assert subprocess.check_output(['git','-C',up,'rev-parse','HEAD'],text=True).strip()==PIN
    origin=subprocess.check_output(['git','-C',up,'show',PIN+':__tests__/resolution.test.ts']).decode()
    assert origin.count(LABEL)==1
    original=origin.split(LABEL)[1].split('path.join(tempDir, \'main.go\'),')[1].split('`')[1]
    assert original.count(BAD)==1
    out={'upstream':PIN,'suite':'__tests__/resolution.test.ts:4043','binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'go':subprocess.check_output(['go','version'],text=True).strip(),'cases':[]}
    for name,src in (('literal',original),('checked_tuple',original.replace(BAD,GOOD))):
        with tempfile.TemporaryDirectory() as work:
            w=Path(work); fixture=w/'src';fixture.mkdir();home=w/'home';home.mkdir()
            env=dict(os.environ, HOME=str(home),XDG_CONFIG_HOME=str(home),SPANNERCG_NO_DAEMON='1',SPANNERCG_KERNEL='0',SPANNERCG_WORKERS='2')
            (fixture/'main.go').write_text(src)
            c=subprocess.run(['go','tool','compile','-o',w/'q.o','main.go'],cwd=fixture,capture_output=True,text=True,env=env)
            if name=='literal':
                assert c.returncode and 'multiple-value' in c.stdout+c.stderr
            else:
                assert c.returncode==0
            edges={}
            for port,cmd,db in ((True,[binary,'--db',w/'graph.db','--repo','fixture','index',fixture],w/'graph.db'),
                                    (False,['node',up/'dist/bin/codegraph.js','index',fixture,'--quiet'],fixture/'.spannercg/spannercg.db')):
                subprocess.run(cmd,check=True,capture_output=True,env=env,timeout=60)
                edges['port' if port else 'reference']=graph(db,port)
            out['cases'].append(dict(name=name,source=src,source_sha256=hashlib.sha256(src.encode()).hexdigest(),compiler_exit=c.returncode,diagnostic=(c.stdout+c.stderr).strip(),observed_calls=edges))
    return out

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('binary',type=Path);p.add_argument('output',type=Path);a=p.parse_args()
    a.output.write_text(json.dumps(go_check(a.upstream.resolve(),a.binary.resolve()),indent=2)+'\n')
