#!/usr/bin/env python3
"""Compile three faults in the actual dependency-free CF component spelling resolver."""
from pathlib import Path
import argparse,hashlib,json,subprocess,tempfile
H=Path(__file__).resolve().parent
SUB=H.parents[1]/'crates/indexer/src/resolution/cfml/spelling.rs'
MUTANTS=[('bind-bare-at-root','dir.join(format!("{s}.cfc"))','std::path::PathBuf::from(format!("{s}.cfc"))'),
         ('ignore-escape','dir = dir.parent()?;','dir = dir.parent().unwrap_or(dir);'),
         ('accept-interior-traversal',"if !tail.split('/').all(ident) {","if false {")]
def main(out):
    original=SUB.read_text()
    with tempfile.TemporaryDirectory() as w:
        w=Path(w); main=w/'lib.rs';main.write_text('mod spelling;\n')
        p=w/'spelling.rs'
        def tests(s):
            p.write_text(s)
            subprocess.run(['rustc','--edition=2021','--test',main,'-o',w/'test'],capture_output=True,check=True)
            return subprocess.run([w/'test'],text=True,capture_output=True,timeout=10)
        b=tests(original);assert b.returncode==0 and '2 passed;' in b.stdout,b.stdout
        rows=[]
        for name,old,new in MUTANTS:
            assert original.count(old)==1,(name,old)
            r=tests(original.replace(old,new));fail=[s.split(' ')[1]for s in r.stdout.splitlines()if s.startswith('test ')and s.endswith(' ... FAILED')]
            assert r.returncode!=0 and fail,r.stdout
            rows.append(dict(name=name,status='killed',failing=fail))
        out.write_text(json.dumps(dict(source_sha256=hashlib.sha256(SUB.read_bytes()).hexdigest(),script_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),baseline_tests=2,mutations=rows),indent=2)+'\n')
if __name__=='__main__':
    a=argparse.ArgumentParser();a.add_argument('out',type=Path);main(a.parse_args().out)
