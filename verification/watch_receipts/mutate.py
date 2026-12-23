"""Compile the exact committed queue module against Cargo-selected dependencies."""
import argparse
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FAULTS = [
    ("report-full-as-named-count", "s.full.is_none().then_some(s.paths.len())", "Some(s.paths.len())",
     "observation_counts_named_and_full_without_path_or_freshness_claim"),
    ("hide-degraded-state", '"degraded": s.failures > MAX_PROMPT_RETRIES', '"degraded": false',
     "tests::repeated_real_waits_degrade_to_bounded_full_repair_not_stop_or_spin"),
]
def digest(b):
    return hashlib.sha256(b).hexdigest()

def run(revision, build):
    commit = subprocess.check_output(["git","-C",ROOT,"rev-parse",revision+"^{commit}"],text=True).strip()
    src = subprocess.check_output(["git","-C",ROOT,"show",commit+":crates/cli/src/watch_queue.rs"]).decode()
    def fingerprints(name):
        return list(build.glob("build/*/*/fingerprint/"+name)) + list(build.glob(".fingerprint/*/"+name))
    fp, = [f for f in fingerprints("test-lib-codeweave_cli") if json.loads(Path(str(f)+".json").read_text())["features"]=="[]"]
    deps = json.loads(Path(str(fp)+".json").read_text())["deps"]
    externs=[];bound={}
    for name in ("tokio","serde_json"):
        d,=[r for r in deps if r[1]==name]
        ident=d[-1].to_bytes(8,"little").hex()
        target,=[f for f in fingerprints("lib-"+name) if f.read_text()==ident]
        if target.parent.name=="fingerprint":
            parent=target.parent.parent
            obj=parent/"out"/("lib"+name+"-"+parent.name+".rlib")
        else:
            obj=build/"deps"/("lib"+name+"-"+target.parent.name.rsplit("-",1)[1]+".rlib")
        if not obj.is_file():
            raise ValueError("missing exact selected dependency "+name)
        bound[name]=obj.name
        externs += ["--extern",name+"="+str(obj)]
    dirs={p.parent for pattern in ("*.rlib","*.so","*.dylib") for p in build.rglob(pattern)}
    args=externs+["-Ldependency="+str(d) for d in sorted(dirs)]
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w);p=tmp/"queue.rs";exe=tmp/"tests"
        def compile_run(body,name=None):
            p.write_text(body)
            r=subprocess.run(["rustc","--edition=2021","--test","--crate-name","watch_observation",*args,p,"-o",exe],cwd=tmp,capture_output=True,timeout=100)
            if r.returncode:
                raise RuntimeError("compiler failure is not a kill: "+r.stderr.decode()[-1500:])
            return subprocess.run([exe,*(["--exact",name] if name else [])],cwd=tmp,capture_output=True,text=True,timeout=30)
        good=compile_run(src)
        assert not good.returncode and "7 passed; 0 failed" in good.stdout, good.stdout
        rows=[]
        for label,old,new,name in FAULTS:
            assert src.count(old)==1,label
            r=compile_run(src.replace(old,new),name)
            if not r.returncode and "1 passed" in r.stdout:
                outcome="survived"
            elif r.returncode and "0 passed; 1 failed" in r.stdout and "test "+name+" ... FAILED" in r.stdout and "panicked at" in r.stdout:
                outcome="killed"
            else:
                raise RuntimeError("invalid test result "+label)
            rows.append({"fault":label,"failing_test":name,"outcome":outcome})
            print(label,outcome,flush=True)
    return {"source_commit":commit,"module_sha256":digest(src.encode()),"runner_sha256":digest(Path(__file__).read_bytes()),"actual_dependencies":bound,"baseline_passed":7,"results":rows}
if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("revision");p.add_argument("build",type=Path);p.add_argument("out",type=Path);a=p.parse_args()
    d=run(a.revision,a.build.resolve());a.out.write_text(json.dumps(d,indent=2)+"\n")
    raise SystemExit(0 if all(r["outcome"]=="killed" for r in d["results"]) else 1)
