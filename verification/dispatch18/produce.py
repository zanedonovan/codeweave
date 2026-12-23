"""Generate offline with the official rustup components; artifact contains only public fixture paths."""
import hashlib,json,os,shutil,subprocess,sys,tempfile
from pathlib import Path
here=Path(__file__).resolve().parent
def run(args,root,env):return subprocess.check_output(args,cwd=root,env=env,stderr=subprocess.STDOUT,text=True,timeout=240)
if __name__=='__main__':
    out,receipt=map(lambda x:Path(x).resolve(),sys.argv[1:]);f=here/'fixture'
    # rust-analyzer records a URI for the source directory. Use a known, otherwise-empty
    # temporary project, never a user's checkout. mkdir is exclusive and no symlinks followed.
    public=Path(tempfile.gettempdir())/'codeweave-public-scip-qualified-receiver-v1'
    public.mkdir(mode=0o700,exist_ok=False)
    try:
        with tempfile.TemporaryDirectory()as d:
            env={**os.environ,'CARGO_NET_OFFLINE':'true','CARGO_TARGET_DIR':d}
            for p in ['Cargo.toml','Cargo.lock','src/lib.rs']:
                dest=public/p;dest.parent.mkdir(exist_ok=True);shutil.copyfile(f/p,dest)
            rv=run(['rust-analyzer','--version'],public,env).strip()
            assert rv=='rust-analyzer 1.100.1 (20ddd01 2026-11-25)',rv
            log=run(['cargo','test','--locked','--offline'],public,env)
            assert '1 passed; 0 failed' in log
            run(['rust-analyzer','scip','.','--output',str(out),'--num-threads','1','--exclude-vendored-libraries'],public,env)
            data=out.read_bytes()
            for s in ['impl#[Store]put().','impl#[Ledger]put().','impl#[Store]`r#type`().','impl#[Store]`café`().','file:///tmp/codeweave-public-scip-qualified-receiver-v1']:
                assert s.encode() in data
            assert b'/workspace/' not in data and b'/home/' not in data
            receipt.write_text(json.dumps(dict(rust_analyzer=rv,rustc=run(['rustc','-Vv'],public,env).splitlines(),cargo_test='1 passed, 0 failed',source_sha256=hashlib.sha256((f/'src/lib.rs').read_bytes()).hexdigest(),artifact_sha256=hashlib.sha256(data).hexdigest(),public_root_uri=public.as_uri(),generator_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),scope='Actual producer and raw occurrence fixture; generator timestamps/ordering may differ on regeneration.'),indent=2)+'\n')
    finally: shutil.rmtree(public)
