#!/usr/bin/env python3
"""Compile three small actual mutations of the isolated Java source identity guard."""
from pathlib import Path
import argparse,hashlib,json,os,subprocess,tempfile
H=Path(__file__).resolve().parent
R=H.parents[1];SUB=R/'crates/kernel/src/java/lombok.rs'
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
MUTANTS=[('accept-arbitrary-import','(known(full)','(true'),
         ('ignore-local-simple-shadow','if self.shadows.contains(name)','if false'),
         ('ignore-local-qualifier-shadow','known(name) && !self.shadows.contains("lombok")','known(name)')]
def main(out):
    original=SUB.read_text()
    with tempfile.TemporaryDirectory() as w:
        w=Path(w);(w/'src').mkdir();(w/'src/lib.rs').write_bytes((H/'mutation_cases.rs').read_bytes())
        sub=w/'src/lombok.rs';sub.write_text(original)
        (w/'Cargo.toml').write_text('[package]\nname="cg-lombok-guard-probe"\nversion="0.0.0"\nedition="2021"\n[dependencies]\ntree-sitter="=0.25.10"\ntree-sitter-java="=0.23.5"\n')
        env=dict(os.environ,CARGO_TARGET_DIR=str(w/'target'))
        def call(*args):return subprocess.run(['cargo',*args],cwd=w,env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=240)
        assert call('generate-lockfile','--offline').returncode==0
        def tests():return call('test','--offline','--locked','--lib')
        b=tests();assert b.returncode==0 and '3 passed;' in b.stdout,b.stdout[-3000:]
        rows=[]
        for name,old,new in MUTANTS:
            assert original.count(old)==1
            sub.write_text(original.replace(old,new));b=tests()
            failed=[x.split(' ')[1] for x in b.stdout.splitlines() if x.startswith('test ') and x.endswith(' ... FAILED')]
            assert b.returncode!=0 and failed,b.stdout[-3000:]
            rows.append(dict(name=name,status='killed',failing=failed))
        out.write_text(json.dumps(dict(source_sha256=sha(SUB),test_sha256=sha(H/'mutation_cases.rs'),script_sha256=sha(Path(__file__)),scope='Three selected Java provider guards, not program-wide mutation score.',baseline_tests=3,mutations=rows),indent=2)+'\n')
if __name__=='__main__':
    a=argparse.ArgumentParser();a.add_argument('output',type=Path);main(a.parse_args().output)
