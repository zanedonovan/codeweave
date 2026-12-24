"""Generate genuine offline Go compiler evidence and a separately altered artifact."""
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

H = Path(__file__).resolve().parent
EMITTER_ARCHIVE = "880cc963e16bdf0e38fe624b8ed278eeddce32efd81056375a00dc1b6a0cfc93"
EMITTER_ELF = "d0725f039ba060ed6ac230200502a4ac24ad6032fa552d26c585f6e153bfe459"
GO_ELF = "b0cc8eb31a9143fda5ec0972f337732cd935765e1db5cfda625f7a34e4a6e974"

def sha(p):
    with open(p, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

def produce(sdk, go_home, proto, cache, out):
    sdk, go_home, proto, cache, out = map(lambda p: Path(p).resolve(), (sdk, go_home, proto, cache, out))
    assert sha(sdk/"scip-go-linux-amd64.tar.gz") == EMITTER_ARCHIVE
    exe = sdk/"scip-go"
    go = go_home/"bin/go"
    assert sha(exe) == EMITTER_ELF and sha(go) == GO_ELF
    lock = json.loads((proto/"package-lock.json").read_bytes())["packages"]
    for name, version, integrity in [
        ("@scip-code/scip", "0.10.0", "sha512-tAQfyCv/Kap1XS3Xw/30JVxUfhmWCvfuIa7SOVOiY7xuUQhCa5A7SfevKVWzzB+6wxVo0rC+jUYSjwSP1YnvKw=="),
        ("@bufbuild/protobuf", "2.17.0", "sha512-hcPkSz6D7MiTU/5VBBhK+kxaYDoOdQ6yJRFJ3kS8Nydp+VZXfg1vrpABKPNod8bXMufsVCmiUJVIKFzCzta4uw=="),
    ]:
        installed = json.loads((proto/"node_modules"/name/"package.json").read_bytes())
        assert installed["version"] == lock["node_modules/"+name]["version"] == version
        assert lock["node_modules/"+name]["integrity"] == integrity
    cache.mkdir(parents=True, exist_ok=True)
    env = {**os.environ, "PATH":str(go.parent)+os.pathsep+os.environ["PATH"],
           "GOCACHE":str(cache), "GOPROXY":"off", "GOSUMDB":"off", "GOWORK":"off",
           "GOTOOLCHAIN":"local", "GOTELEMETRY":"off", "GOENV":"off", "GOFLAGS":"",
           "CGO_ENABLED":"0"}
    version = subprocess.check_output([exe,"--version"], env=env, text=True, timeout=10).strip()
    go_version = subprocess.check_output([go,"version"], env=env, text=True, timeout=10).strip()
    assert version == "0.2.10" and go_version == "go version go1.23.12 linux/amd64"
    out.mkdir(exist_ok=False, parents=True)
    with tempfile.TemporaryDirectory(prefix="codeweave-go29-") as dirname:
        r = Path(dirname)
        for p in (H/"fixture").iterdir():
            shutil.copyfile(p, r/p.name)
        compiler = []
        def emit(dst):
            # Compile the authored inert fixture only; no application execution.
            c = subprocess.run([go,"test","./..."],cwd=r,env=env,check=True,capture_output=True,timeout=120)
            compiler.append({"rc":c.returncode,"stdout_sha256":hashlib.sha256(c.stdout).hexdigest(),
                             "stderr_sha256":hashlib.sha256(c.stderr).hexdigest()})
            subprocess.run([exe,"index","--module-path","example.invalid/ledger",
                            "--module-version","v1.2.3","--repository-remote",
                            "https://example.invalid/ledger","--output","graph.scip","./..."],
                           cwd=r,env=env,check=True,capture_output=True,timeout=120)
            local = r/"graph.scip"
            assert local.is_file() and local.stat().st_size>0
            shutil.move(local, dst)
        emit(out/"compiler.scip")
        tampered = json.loads(subprocess.check_output(
            ["node",H/"alter.mjs",proto,out/"compiler.scip",out/"altered.scip",r],
            text=True,timeout=30))
        p=r/"ledger.go"
        p.write_bytes(b"// moved declaration line\n"+p.read_bytes())
        emit(out/"moved.scip")
        assert all(b"/workspace/" not in f.read_bytes() and b"/home/" not in f.read_bytes()
                   for f in out.glob("*.scip"))
    receipt = {"emitter":"scip-go "+version, "emitter_archive_sha256":EMITTER_ARCHIVE,
               "emitter_sha256":EMITTER_ELF, "go_version":go_version, "go_sha256":GO_ELF,
               "decoder_lock_sha256":sha(proto/"package-lock.json"), "compiler":compiler,
               "tampered":tampered, "fixture_sha256":{p.name:sha(p) for p in (H/"fixture").iterdir()},
               "artifacts_sha256":{p.name:sha(p) for p in out.glob("*.scip")},
               "producer_sha256":sha(__file__), "alter_sha256":sha(H/"alter.mjs"),
               "scope":"Actual authenticated scip-go producer and Go compiler on inert synthetic source, separate single shifted-definition counterfactual, no analyzed project execution."}
    (out/"compiler.json").write_text(json.dumps(receipt,indent=2)+"\n")
    print("actual compiler artifacts:",len(receipt["artifacts_sha256"]))

if __name__=="__main__":
    produce(*sys.argv[1:])
