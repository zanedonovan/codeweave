"""One distinct genuine same-line overload collision control."""
import hashlib
import json
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path
from produce import H,DEPS,validate,sha,digest

OLD="17152420f5740820dbda04a5d4f0cfa132fb8e79369279474f15b90084158a0a"
def run(sdk,old,new,out):
    sdk,old,new,out=map(lambda p:Path(p).resolve(),(sdk,old,new,out))
    assert sha(old)==OLD
    before,after=sha(old),sha(new)
    m,plugin,release=validate(sdk)
    cp=os.pathsep.join(map(str,[plugin,*[sdk/n for n in DEPS]]))
    decode_cp=os.pathsep.join(str(sdk/n) for n in DEPS if not n.startswith("scip-shared"))
    env={**os.environ,"LLVM_PROFILE_FILE":os.devnull}
    reports={};compiler=[]
    with tempfile.TemporaryDirectory(prefix="cw-java30-collision-") as dirname:
        r=Path(dirname);src=r/"project";shutil.copytree(H/"collision",src)
        classes=r/"classes";classes.mkdir();shards=r/"shards";shards.mkdir();decoder=r/"decoder";decoder.mkdir()
        def execute(cmd,cwd,label):
            p=subprocess.run(cmd,cwd=cwd,env=env,capture_output=True,timeout=60)
            assert p.returncode==0,(label,p.returncode,p.stderr.decode(errors="replace")[-1200:])
            compiler.append({"label":label,"rc":p.returncode,"stdout_sha256":digest(p.stdout),"stderr_sha256":digest(p.stderr)})
            return p.stdout
        execute(["javac","-proc:none","-encoding","UTF-8","-cp",decode_cp,"-d",str(decoder),str(H/"Artifacts.java")],r,"decoder")
        java_cp=os.pathsep.join([str(decoder),decode_cp])
        execute(["javac","-proc:none","-encoding","UTF-8","-processorpath",cp,
                 f"-Xplugin:scip -sourceroot:{src} -targetroot:{shards}","-d",str(classes),str(src/"ledger/Collision.java")],src,"compiler")
        assert len(list(shards.rglob("*.scip")))==1
        artifact=r/"compiler.scip"
        execute(["/usr/bin/java","-jar",str(release),"aggregate","--no-parallel","--output",str(artifact),str(shards)],src,"aggregate")
        decoded=execute(["/usr/bin/java","-cp",java_cp,"Artifacts","inspect",str(artifact)],r,"decode").decode()
        wanted=[
            "OCC\tledger/Collision.java\t[1, 22, 27]\t1\tscip-java maven . . ledger/Collision#twice().",
            "OCC\tledger/Collision.java\t[1, 50, 55]\t1\tscip-java maven . . ledger/Collision#twice(+1).",
        ]
        actual=[x for x in decoded.splitlines() if "#twice(" in x]
        assert actual==wanted,actual
        for label,exe in (("old",old),("candidate",new)):
            db=r/(label+".sqlite")
            cli_env={**os.environ}
            if exe==old:cli_env["LLVM_PROFILE_FILE"]=os.devnull
            def command(op):
                q=subprocess.run([exe,"--repo","r","--db",db,op,src,"--scip",artifact],env=cli_env,capture_output=True,timeout=60)
                assert q.returncode==0,q.stderr.decode(errors="replace")[-1200:]
                return json.loads(q.stdout)
            command("index")
            with sqlite3.connect(f"file:{db}?mode=ro",uri=True) as c:
                rows=c.execute("select id, name, start_line, scip, data from node where name='twice' order by data").fetchall()
                assert len(rows)==2 and len({x[0]for x in rows})==2
                pins=sorted((x[2],json.loads(x[4])["startColumn"],x[3])for x in rows)
                assert pins==[(2,18,"scip-java maven . . ledger/Collision#twice()."),(2,46,"scip-java maven . . ledger/Collision#twice(+1).")]
                assert not c.execute("select 1 from node where scip like '%<init>%'").fetchone()
            assert not command("sync")["published"]
            reports[label]={"unique_ids":[x[0]for x in sorted(rows)],"pins":pins,"no_op":True}
        assert reports["old"]==reports["candidate"]
        artsha=sha(artifact)
    assert sha(old)==before and sha(new)==after
    result={"previous_cli_sha256":before,"candidate_cli_sha256":after,"source_sha256":sha(H/"collision/ledger/Collision.java"),
            "source_build_receipt_sha256":sha(sdk/"source-build.json"),"driver_sha256":sha(__file__),
            "producer_driver_sha256":sha(H/"produce.py"),"decoder_source_sha256":sha(H/"Artifacts.java"),
            "actual_aggregate_sha256":artsha,"compiler_runs":compiler,"actual_compiler_definition_spans":[[1,22,27],[1,50,55]],
            "reports":reports,"scope":"One distinct genuine source/SDK control of complete same-line overload publication; original raw/incomplete group separately vetoed in native tests, no original denominator change."}
    out.write_text(json.dumps(result,indent=2)+"\n")
    print("Actual same-line canonical overloads retained",len(reports["candidate"]["pins"]))
if __name__=="__main__":run(*sys.argv[1:])
