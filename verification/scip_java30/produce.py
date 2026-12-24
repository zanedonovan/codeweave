"""Actual official source-built scip-javac and release aggregator on inert Java fixture.

All raw compiler artifacts and source SDK installations stay local/private.
"""
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

H=Path(__file__).resolve().parent
RELEASE="a694cae143c32c5b6226362fb4bd268a8d13d3cd9b482819b3b0029a9a97b8fe"
SOURCE_COMMIT="a609ba1adaf630292df5a73ec4ba06c170caba93"
SOURCE_TREE="f4deb2915571e5071df26a5482140883af2bffc7"
BUILT="b6891563bc47398578dbb259163fd1bcabb424801a00a6076e80082a08412de0"
DEPS={
    "scip-shared-0.13.1.jar":"8c58e069af784b178347849f9b0e127781d9070210201ac6617947ace4f895be",
    "scip-java-bindings-0.9.0.jar":"ab1c627cb9ff6a8b0f05d91ee329c0ef281819ed011a2b2806fa7ea5f16c1006",
    "protobuf-java-4.34.2.jar":"780e269712d59ae34b87b702ce26aede7982804299dd56a65aa84bda6c145268",
}
def sha(p):
    with open(p,"rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def digest(b):return hashlib.sha256(b).hexdigest()

def validate(sdk):
    b=sdk/"scip-javac-0.13.1-source-built.jar"
    release=sdk/"scip-java-v0.13.1"
    m=json.loads((sdk/"source-build.json").read_bytes())
    proof=json.loads((sdk/"official-commit.json").read_bytes())
    assert proof["sha"]==m["source_commit"]==SOURCE_COMMIT
    assert proof["commit"]["tree"]["sha"]==m["source_tree"]==SOURCE_TREE
    assert proof["commit"]["verification"]["verified"] and proof["commit"]["verification"]["reason"]=="valid"
    assert m["compile_exit"]==0 and sha(b)==m["source_built_jar_sha256"]==BUILT
    assert sha(release)==m["official_release_asset_sha256"]==RELEASE
    assert sha(sdk/"scip-java-v0.13.1.sha256")=="d871ff4837f26d81a436e8b6dc42a08d2c5c0d6f0f99e56902506ac2bebd9870"
    assert (sdk/"scip-java-v0.13.1.sha256").read_text().split()[0]==RELEASE
    assert m["authenticated_dependency_jars_sha256"]==DEPS
    r=sdk/"official-source"
    git=lambda *a:subprocess.check_output(["git","-C",r,*a])
    assert git("rev-parse","HEAD").decode().strip()==SOURCE_COMMIT
    assert git("rev-parse","HEAD^{tree}").decode().strip()==SOURCE_TREE
    assert len(m["source_blob_sha256"])==16 and m["source_files"]==15
    for name,h in m["source_blob_sha256"].items():
        assert name.startswith("scip-javac/src/main/") and digest(git("show","HEAD:"+name))==h
        assert sha(sdk/"source-build"/name)==h
    assert sha(sdk/"source-build/compile.log")==m["initial_setup_rejected"]["log_sha256"]
    assert sha(sdk/"source-build/compile-source-target.log")==m["compile_log_sha256"]
    with zipfile.ZipFile(release) as z:
        assert z.read("coursier/bootstrap/launcher/bootstrap-jar-urls")==b""
        assets=z.read("coursier/bootstrap/launcher/bootstrap-jar-resources").decode().splitlines()
        assert all("coursier/bootstrap/launcher/jars/"+n in z.namelist() for n in assets)
        for name,h in DEPS.items():
            n=[n for n in z.namelist() if n.rsplit("/",1)[-1]==name]
            assert len(n)==1 and z.read(n[0])==(sdk/name).read_bytes() and sha(sdk/name)==h
    with zipfile.ZipFile(b) as z:
        assert z.read("META-INF/services/com.sun.source.util.Plugin")==b"org.scip_code.scip_java.javac.ScipPlugin\n"
    return m,b,release

def produce(sdk,out):
    sdk,out=map(lambda p:Path(p).resolve(),(sdk,out))
    m,plugin,release=validate(sdk)
    out.mkdir(exist_ok=False,parents=True)
    env={**os.environ,"LLVM_PROFILE_FILE":os.devnull}
    compiler_path=shutil.which("javac");assert compiler_path
    version=subprocess.check_output([compiler_path,"-version"],stderr=subprocess.STDOUT,text=True,env=env).strip()
    assert version==m["compiler"]
    cp=os.pathsep.join(map(str,[plugin,*[sdk/n for n in DEPS]]))
    decode_cp=os.pathsep.join(str(sdk/n) for n in DEPS if not n.startswith("scip-shared"))
    compiler=[]
    cases=[]
    with tempfile.TemporaryDirectory(prefix="cw-java30-") as dirname:
        r=Path(dirname);src=r/"project";shutil.copytree(H/"fixture",src)
        decoder=r/"decoder";decoder.mkdir()
        def execute(cmd,cwd,label):
            p=subprocess.run(cmd,cwd=cwd,env=env,capture_output=True,timeout=90)
            (out/(label+".log")).write_bytes(p.stdout+p.stderr)
            row={"label":label,"rc":p.returncode,"stdout_sha256":digest(p.stdout),"stderr_sha256":digest(p.stderr)}
            assert p.returncode==0,(label,p.returncode,p.stderr.decode(errors="replace")[-1200:])
            compiler.append(row);return p.stdout
        execute([compiler_path,"-proc:none","-encoding","UTF-8","-cp",decode_cp,"-d",str(decoder),str(H/"Artifacts.java")],r,"decoder")
        java_cp=os.pathsep.join([str(decoder),decode_cp])
        def emit(label):
            classes=r/(label+"-classes");classes.mkdir();shards=r/(label+"-shards");shards.mkdir()
            execute([compiler_path,"-proc:none","-encoding","UTF-8","-processorpath",cp,
                     f"-Xplugin:scip -sourceroot:{src} -targetroot:{shards}","-d",str(classes),
                     *map(str,sorted(src.rglob("*.java")))],src,label+"-compile")
            shard_files=sorted(shards.rglob("*.scip"));assert len(shard_files)==5 and all(p.stat().st_size>0 for p in shard_files)
            artifact=out/(label+".scip")
            execute(["/usr/bin/java","-jar",str(release),"aggregate","--no-parallel","--output",str(artifact),str(shards)],src,label+"-aggregate")
            assert artifact.is_file() and artifact.stat().st_size>0
            decoded=execute(["/usr/bin/java","-cp",java_cp,"Artifacts","inspect",str(artifact)],r,label+"-decoded").decode()
            docs=[line.split("\t")[1:] for line in decoded.splitlines() if line.startswith("DOC\t")]
            assert sorted(x[0] for x in docs)==["ledger/Cart.java","ledger/Payer.java","ledger/Peer.java","ledger/Status.java","ledger/Wallet.java"]
            assert all(x[1]=="0" for x in docs)  # actual producer encoding unknown, not invented UTF16
            javap=execute(["/usr/bin/java","-m","jdk.jdeps/com.sun.tools.javap.Main","-cp",str(classes),
                          "-p","-s","ledger.Wallet","ledger.Peer","ledger.Payer","ledger.Cart"],r,label+"-javap").decode()
            assert "public int pay(int);" in javap and "(I)I" in javap
            assert "public int pay(java.lang.String);" in javap and "(Ljava/lang/String;)I" in javap
            assert "public ledger.Wallet();" in javap and "()V" in javap
            cases.append({"label":label,"documents":[{"path":x[0],"encoding":int(x[1]),"occurrences":int(x[2])} for x in docs],
                          "actual_shard_count":len(shard_files),"shards_sha256":{p.relative_to(shards).as_posix():sha(p) for p in shard_files},
                          "javap_descriptor_certificates":3})
            return artifact
        genuine=emit("compiler")
        altered=out/"altered.scip"
        witness=execute(["/usr/bin/java","-cp",java_cp,"Artifacts","alter",str(genuine),str(altered),str(src)],r,"alter-counterfactual").decode().strip().split("\t")
        assert witness==["ALTER","ledger/Wallet.java","scip-java maven . . ledger/Wallet#pay().","[5, 25, 28]","[5, 66, 69]","0"]
        p=src/"ledger/Wallet.java";p.write_bytes(b"// moved declaration line\n"+p.read_bytes())
        emit("moved")
    receipt={"source_commit":SOURCE_COMMIT,"source_tree":SOURCE_TREE,"official_release_asset_sha256":RELEASE,
             "source_build_receipt_sha256":sha(sdk/"source-build.json"),"source_built_plugin_sha256":BUILT,
             "authenticated_dependency_jars_sha256":DEPS,"compiler":version,
             "compiler_executable_sha256":sha(Path(compiler_path).resolve()),"jdk_launcher_sha256":sha(Path("/usr/bin/java").resolve()),
             "source_build_initial_setup_rejected":m["initial_setup_rejected"],"source_build_compiler_options":m["compiler_options"],
             "maven_plugin_never_executed":True,"maven_pgp_not_independently_authenticated":True,
             "compiler_runs":compiler,"actual_compiler_cases":cases,
             "fixture_sha256":{p.relative_to(H/"fixture").as_posix():sha(p) for p in sorted((H/"fixture").rglob("*.java"))},
             "artifacts_sha256":{p.name:sha(p) for p in out.glob("*.scip")},
             "tampered":{"path":witness[1],"symbol":witness[2],"definition_span":json.loads(witness[3]),"altered_span":json.loads(witness[4]),"encoding":0,"all_other_decoded_fields_preserved":True},
             "producer_sha256":sha(__file__),"decoder_source_sha256":sha(H/"Artifacts.java"),
             "scope":"Actual authenticated official source-built SCIP producer, direct actual javac compiler and strong official release aggregation on inert authored fixture; separate one-range counterfactual, no project execution or public raw index."}
    (out/"compiler.json").write_text(json.dumps(receipt,indent=2)+"\n")
    print("Actual compiler cases",len(cases),"artifacts",len(receipt["artifacts_sha256"]))
if __name__=="__main__":
    produce(*sys.argv[1:])
