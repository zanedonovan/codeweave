#!/usr/bin/env python3
"""Compile selected local mutations of the real single-file publication policy."""
from pathlib import Path
import argparse,hashlib,json,os,shutil,subprocess,tempfile
H=Path(__file__).resolve().parent
R=H.parents[1];SUB=R/'crates/kernel/src/script_imports.rs'
MUTANTS=[('skip-lua-shadow','self.dynamic || self.blocked.contains("require")','self.dynamic'),
         ('treat-evaluated-symbol-as-package','&& evaluated != Some(true)',''),
         ('accept-quietly-for-loadNamespace','"library" | "require" | "requireNamespace")','"library" | "require" | "requireNamespace" | "loadNamespace")')]
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def main(out):
    original=SUB.read_text()
    with tempfile.TemporaryDirectory() as tmp:
        w=Path(tmp);(w/'src').mkdir();p=w/'src/script_imports.rs'
        (w/'Cargo.toml').write_text('[package]\nname="loader-guard-witness"\nversion="0.1.0"\nedition="2021"\n[dependencies]\ntree-sitter="=0.25.10"\ntree-sitter-r="=1.2.0"\ntree-sitter-luau="=1.2.0"\n')
        (w/'src/lib.rs').write_text('mod script_imports;\n')
        shutil.copyfile(R/'Cargo.lock',w/'Cargo.lock')
        env=dict(os.environ,CARGO_TARGET_DIR=str(w/'target'),CARGO_NET_OFFLINE='true',CARGO_INCREMENTAL='0',CARGO_PROFILE_DEV_DEBUG='0',CARGO_PROFILE_TEST_DEBUG='0',CARGO_BUILD_JOBS='2')
        p.write_text(original)
        # Reuse the workspace lock's transitive versions. Cargo prunes unused
        # entries for this smaller witness; no project program or network runs.
        subprocess.run(['cargo','check','--offline','--tests'],cwd=w,env=env,check=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        def run(body):
            p.write_text(body)
            return subprocess.run(['cargo','test','--offline','--locked','--lib'],cwd=w,env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=120)
        b=run(original);assert b.returncode==0 and '2 passed;' in b.stdout,(b.stderr,b.stdout)
        rows=[]
        for name,old,new in MUTANTS:
            assert original.count(old)==1,(name,old)
            r=run(original.replace(old,new));fail=[s.split(' ')[1]for s in r.stdout.splitlines()if s.startswith('test ')and s.endswith(' ... FAILED')]
            assert r.returncode!=0 and fail,(r.stdout,r.stderr)
            rows.append(dict(name=name,status='killed',failing=fail))
        out.write_text(json.dumps(dict(source_sha256=sha(SUB),script_sha256=sha(Path(__file__)),baseline_tests=2,mutations=rows),indent=2)+'\n')
if __name__=='__main__':
    a=argparse.ArgumentParser();a.add_argument('out',type=Path);main(a.parse_args().out)
