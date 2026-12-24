"""Five exact compiling Java SCIP guard faults, not a whole-program score."""
import hashlib,io,json,subprocess,sys,tarfile,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
def sha(p):
    with Path(p).open("rb")as f:return hashlib.file_digest(f,"sha256").hexdigest()
PLAN=[
    ("accept-java-enclosing-definition","overlay.rs",
     "if o.roles & 1 != 0 {\n                if let Some(java) = &java {",
     "if o.roles & 1 != 0 {\n                if let Some(java) = java.as_ref().filter(|_| false) {",
     "overlay::tests::java_overlay_requires_actual_source_names_and_terminal_invocation"),
    ("ignore-java-terminal-descriptor-kind","overlay/java_names.rs",
     "(n.shape == shape","(true",
     "overlay::java_names::tests::exact_java_declarations_and_descriptor_categories_and_duplicate_ids"),
    ("ignore-java-duplicate-graph-id","overlay/java_names.rs",
     "if ids.get(node.id.as_str()) != Some(&1)","if false",
     "overlay::java_names::tests::exact_java_declarations_and_descriptor_categories_and_duplicate_ids"),
    ("invert-java-actual-invocation-site","overlay/java_names.rs",
     "&& self.calls.contains(&span)","&& !self.calls.contains(&span)",
     "overlay::java_names::tests::exact_java_invocation_not_method_reference_field_or_constructor"),
    ("ignore-java-complete-source-collision-census","overlay/java_names.rs",
     "counts.get(&group) == certified.get(&group)","true",
     "overlay::java_names::tests::exact_java_declarations_and_descriptor_categories_and_duplicate_ids"),
]
def inputs(target):
    marks=[json.loads(p.read_bytes())for p in target.rglob("test-lib-cg_indexer.json")]
    [unit]=[m for m in marks if json.loads(m["features"])==[]]
    dirs=sorted({p.parent.resolve()for pattern in ("*.so","*.dylib","*.rlib","*.a")for p in target.rglob(pattern)})
    deps={}
    for _,name,_,identity in unit["deps"]:
        paths=set()
        for f in target.rglob("lib-"+name):
            raw=f.read_text()
            if len(raw)==16 and int.from_bytes(bytes.fromhex(raw),"little")==identity:
                h=f.parent.parent.name if f.parent.name=="fingerprint" else f.parent.name.rsplit("-",1)[-1]
                paths.update(target.rglob("lib"+name+"-"+h+".rlib"))
        if len(paths)!=1:raise RuntimeError("missing or ambiguous locked dependency: "+name)
        deps[name]=paths.pop().resolve()
    ext=[a for n,p in sorted(deps.items())for a in ("--extern",f"{n}={p}")]
    links=[a for d in dirs for a in ("-Ldependency="+str(d),"-Lnative="+str(d))]
    return ext+links,deps
def run(root,revision,target,out):
    root,target,out=map(lambda p:Path(p).resolve(),(root,target,out))
    assert subprocess.check_output(["git","-C",root,"rev-parse","--verify",revision+"^{commit}"],text=True).strip()==revision
    flags,deps=inputs(target)
    records=[];baselines=[]
    with tempfile.TemporaryDirectory(prefix="cw30-scip-mutants-")as tmp:
        tmp=Path(tmp);archive=subprocess.check_output(["git","-C",root,"archive",revision,"crates/indexer/src"])
        with tarfile.open(fileobj=io.BytesIO(archive))as f:f.extractall(tmp,filter="data")
        src=tmp/"crates/indexer/src";exe=tmp/"indexer-tests"
        def compile():
            p=subprocess.run(["rustc","--crate-name","cg_indexer","--edition=2021","-Awarnings","--test","-Cstrip=symbols","-Cdebuginfo=0",src/"lib.rs",*flags,"-o",exe],capture_output=True,timeout=240)
            if p.returncode:raise RuntimeError("compile not a mutation kill: "+p.stderr.decode()[-1500:])
            size=sum(p.stat().st_size for p in tmp.rglob("*")if p.is_file())
            assert size<250*1024**2
            return size
        size=compile()
        for name in dict.fromkeys(p[-1] for p in PLAN):
            p=subprocess.run([exe,name,"--exact"],capture_output=True,text=True,timeout=60)
            assert p.returncode==0 and f"test {name} ... ok" in p.stdout and "1 passed; 0 failed" in p.stdout
            baselines.append({"test":name,"result":"passed","binary_sha256":sha(exe),"scratch_bytes":size})
        exe.unlink()
        for title,file,before,after,name in PLAN:
            p=src/file;original=p.read_text();assert original.count(before)==1,(title,"changed mutation anchor")
            p.write_text(original.replace(before,after))
            size=compile()
            r=subprocess.run([exe,name,"--exact"],capture_output=True,text=True,timeout=60)
            assert r.returncode==101 and f"test {name} ... FAILED"in r.stdout and "0 passed; 1 failed"in r.stdout and "panicked at"in r.stdout,(title,r.stdout[-900:],r.stderr[-900:])
            records.append({"name":title,"test":name,"state":"killed","binary_sha256":sha(exe),"scratch_bytes":size})
            print(records[-1],flush=True);p.write_text(original);exe.unlink()
        source={n:sha(src/n)for n in ("overlay.rs","overlay/java_names.rs","overlay/tests.rs")}
    result={"product_commit":revision,"product_tree":subprocess.check_output(["git","-C",root,"rev-parse",revision+"^{tree}"],text=True).strip(),"toolchain":subprocess.check_output(["rustc","-V"],text=True).strip(),"source_sha256":source,"cargo_lock_sha256":hashlib.sha256(subprocess.check_output(["git","-C",root,"show",revision+":Cargo.lock"])).hexdigest(),"direct_dependency_sha256":{n:sha(p)for n,p in deps.items()},"baselines":baselines,"mutations":records,"script_sha256":sha(__file__),"scope":"Five selected compiling faults from immutable source and existing locked native test dependencies. Neither compilation failure nor unrelated failure credited."}
    out.write_text(json.dumps(result,indent=2)+"\n")
    return result
if __name__=="__main__":run(*sys.argv[1:])
