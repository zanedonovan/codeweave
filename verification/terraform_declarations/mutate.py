#!/usr/bin/env python3
"""Actual compiled faults in a production identity helper; no HCL execution or providers."""
from pathlib import Path
import argparse,hashlib,json,subprocess,tempfile
H=Path(__file__).resolve().parent
SUB=H.parents[1]/'crates/indexer/src/iac_links/remote.rs'
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
MUTANTS=[('accept-similarly-named-provider','source != "cloudposse/stack-config/yaml//modules/remote-state"','!source.ends_with("/remote-state")'),
         ('ignore-unsafe-component','!component.split(\'/\').all(valid_component_part)','false'),
         ('borrow-sibling-layout','let root = component_root(consumer)?;','let root = component_root(consumer).unwrap_or("components/terraform");')]
def main(out):
    original=SUB.read_text()
    with tempfile.TemporaryDirectory() as w:
        w=Path(w); main=w/'lib.rs';main.write_text('mod remote;\n')
        p=w/'remote.rs'
        def tests(source):
            p.write_text(source)
            subprocess.run(['rustc','--edition=2021','--test',main,'-o',w/'test'],capture_output=True,check=True)
            return subprocess.run([w/'test'],text=True,capture_output=True,timeout=10)
        b=tests(original);assert b.returncode==0 and '3 passed;' in b.stdout,b.stdout
        rows=[]
        for name,old,new in MUTANTS:
            assert original.count(old)==1
            r=tests(original.replace(old,new));failed=[s.split(' ')[1]for s in r.stdout.splitlines()if s.startswith('test ')and s.endswith(' ... FAILED')]
            assert r.returncode!=0 and failed,r.stdout
            rows.append(dict(name=name,status='killed',failing=failed))
        out.write_text(json.dumps(dict(source_sha256=sha(SUB),script_sha256=sha(Path(__file__)),scope='Three selected faults in static Terraform adapter/navigation identity only',baseline_tests=3,mutations=rows),indent=2)+'\n')
if __name__=='__main__':
    a=argparse.ArgumentParser();a.add_argument('output',type=Path);main(a.parse_args().output)
