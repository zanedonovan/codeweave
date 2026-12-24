"""Generate genuine offline Python SCIP and one separately labelled counterfactual."""
import hashlib,json,os,shutil,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
INTEGRITY="sha512-sSQASCJ022nX6tygIxxK4prCNjWBw/fhXkk8kc60BRdS37ECAFtTU3pGXTf7rOb6JCoc+bhB6EtLnrHR3wZfbw=="
def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def produce(sdk,proto,out):
    sdk,proto,out=map(lambda p:Path(p).resolve(),(sdk,proto,out))
    out.mkdir(exist_ok=False,parents=True)
    package=json.loads((sdk/"node_modules/@sourcegraph/scip-python/package.json").read_bytes())
    locked=json.loads((sdk/"package-lock.json").read_bytes())["packages"]["node_modules/@sourcegraph/scip-python"]
    assert package["version"]==locked["version"]=="0.6.8" and locked["integrity"]==INTEGRITY
    env={**os.environ,"NO_COLOR":"1","npm_config_offline":"true"}
    exe=sdk/"node_modules/.bin/scip-python"
    version=subprocess.check_output([exe,"--version"],env=env,text=True,timeout=10).strip()
    assert version=="0.6.8"
    # Use a fixed synthetic path, not a local user's checkout URI.
    r=Path(tempfile.gettempdir())/"codeweave-public-python27"
    r.mkdir(exist_ok=False,mode=0o700)
    try:
        for p in (H/"fixture").iterdir():shutil.copyfile(p,r/p.name)
        cfg=r/"environment.json";cfg.write_text("[]\n")
        def emit(dst):
            subprocess.run([exe,"index","--project-name","codeweave-python27","--project-version","1.0.0",
                            "--cwd",r,"--environment",cfg,"--output",dst,"--quiet"],
                           cwd=r,env=env,check=True,capture_output=True,timeout=120)
            assert dst.is_file() and dst.stat().st_size>0
        emit(out/"compiler.scip")
        tampered=json.loads(subprocess.check_output(["node",H/"alter.mjs",proto,out/"compiler.scip",out/"altered.scip",r],text=True,timeout=30))
        # Controlled inert fixture only; not execution of an analyzed checkout.
        compiled=subprocess.run([sys.executable,"-B","-c","import cart; assert cart.direct(3)==cart.wrapped(3)==0; assert cart.own(2)==cart.utf(2)==3; assert cart.peer(2)==4; assert cart.captured().__name__=='settle_invoice'; assert cart.held().__name__=='charge'; assert cart.rate()==3"],cwd=r,check=True,capture_output=True)
        p=r/"ledger.py";p.write_bytes(b"# moved one declaration line\n"+p.read_bytes());emit(out/"moved.scip")
        assert all(b"/workspace/" not in f.read_bytes() and b"/home/" not in f.read_bytes() for f in out.glob("*.scip"))
        receipt={"emitter":"@sourcegraph/scip-python@"+version,"npm_integrity":INTEGRITY,"package_lock_sha256":sha(sdk/"package-lock.json"),"python_version":sys.version.split()[0],"controlled_literal_result":compiled.returncode,"tampered":tampered,"fixture_sha256":{p.name:sha(p)for p in (H/"fixture").iterdir()},"artifacts_sha256":{p.name:sha(p)for p in out.glob("*.scip")},"producer_sha256":sha(__file__),"alter_sha256":sha(H/"alter.mjs"),"scope":"Genuine offline produced artifacts and separate shifted-def counterfactual. Only controlled synthetic source functions executed; no analyzed project execution."}
        (out/"compiler.json").write_text(json.dumps(receipt,indent=2)+"\n")
        print(json.dumps(receipt))
    finally:shutil.rmtree(r)
if __name__=="__main__":produce(*sys.argv[1:])
