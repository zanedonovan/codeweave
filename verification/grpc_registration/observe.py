#!/usr/bin/env python3
"""Check published Go compiler output, in-process gRPC requests, and static indexer navigation."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "quality"))
from framework_matrix import PIN, read
DIR = HERE.parents[1] / "crates/indexer/tests/fixtures"
SRC = DIR / "grpc_registration"
RAW = DIR / "grpc_registration_raw"
TAG = "go-grpc-registration"
ORIG_TAG = "go-grpc-stub-impl"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def command(argv, cwd, env=None):
    p = subprocess.run(argv, cwd=cwd, env=env, capture_output=True, text=True, timeout=100)
    if p.returncode:
        raise RuntimeError(f"{argv}: {p.stderr[-2000:]} {p.stdout[-1400:]}")
    return p.stdout.strip()


def go_runtime(case, files):
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        for name, text in files.items():
            dest = root / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(text)
        shutil.copy(HERE/"witness_test.go", root/"app/witness_test.go")
        env = dict(os.environ, GOPROXY="off", GOTOOLCHAIN="local",
                   GRPC_WITNESS_MODE={"registered":"", "deleted":"absent", "mutated":"mutated"}[case])
        out = command(["go","test","-count=1","-v","./..."], root, env)
        rows = sorted(l for l in out.splitlines() if l.startswith(("registered ","absent ","mutated ")))
        assert len(rows)==2, rows
        return rows


def regeneration():
    with tempfile.TemporaryDirectory() as work:
        root=Path(work)
        command(["protoc","--go_out="+str(root),"--go_opt=paths=source_relative",
                 "--go-grpc_out="+str(root),"--go-grpc_opt=paths=source_relative","bankpb/bank.proto"], SRC)
        for name in ("bank.pb.go","bank_grpc.pb.go"):
            assert (SRC/"bankpb"/name).read_bytes() == (root/"bankpb"/name).read_bytes(), name
    return {tool:command([tool,flag],SRC) for tool,flag in [("go","version"),("protoc","--version"),
            ("protoc-gen-go","--version"),("protoc-gen-go-grpc","--version")]}


def run(files, bins, upstream):
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w)
        root=tmp/"repo";root.mkdir()
        for name,text in files.items():
            p=root/name;p.parent.mkdir(exist_ok=True,parents=True);p.write_text(text)
        env=dict(os.environ,HOME=str(tmp),XDG_CONFIG_HOME=str(tmp),SPANNERCG_NO_DAEMON="1",
                 SPANNERCG_WORKERS="2",SPANNERCG_KERNEL="0",LLVM_PROFILE_FILE=str(tmp/"cli-%p.profraw"))
        res={}
        for name,b in [*bins.items(),("original",upstream/"dist/bin/codegraph.js")]:
            rust=name!="original"
            db=tmp/(name+".sqlite") if rust else root/".spannercg/spannercg.db"
            argv=[b,"--db",db,"--repo","sample","index",root] if rust else ["node",b,"index",root,"--quiet"]
            command(argv,tmp,env)
            graph,synth,_=read(db,rust)
            res[name]={
                "typed":sorted(synth.get(TAG,set())),
                "upstream_fallback_tag":sorted(synth.get(ORIG_TAG,set())),
                "fallback_or_adapter_direct_calls":sorted(e for e in graph if e[1]=="calls" and
                    (e[0][0],e[2][0]) in {("tx_grpc.pb.go","msg_server.go"),("bankpb/bank_grpc.pb.go","keeper/server.go")})
            }
            if rust and name=="candidate" and "keeper/server.go" in files:
                for rpc in ["Send","MultiSend"]:
                    pre=[b,"--db",db,"--repo","sample"]
                    impact=json.loads(command([*pre,"impact",rpc,"--file","keeper/server.go","--depth","1"],tmp,env))
                    callers=json.loads(command([*pre,"callers",rpc,"--file","keeper/server.go"],tmp,env))
                    typed=lambda x: any(e["kind"]=="registered_implementation" for e in x["edges"])
                    assert typed(impact)==bool(res[name]["typed"]) and not typed(callers)
        return res


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream",type=Path);parser.add_argument("--binary",required=True,type=Path)
    parser.add_argument("--baseline",required=True,type=Path);parser.add_argument("--output",required=True,type=Path)
    args=parser.parse_args();up=args.upstream.resolve()
    bins={"candidate":args.binary.resolve(),"baseline":args.baseline.resolve()}
    assert command(["git","rev-parse","HEAD"],up)==PIN
    literals=json.loads(command(["node",HERE.parent/"quality/original_fixtures.cjs",up,"--framework-integration"],up))
    cases={}
    for name in ["original","generated_only"]:
        files=json.loads((RAW/(name+".json")).read_text())
        assert any(c["files"]==files for c in literals)
        cases[name]=files
    good={p.relative_to(SRC).as_posix():p.read_text() for p in sorted(SRC.rglob("*")) if p.is_file() and "licenses" not in p.parts}
    app="app/register.go"
    removed={**good,app:"\n".join(l for l in good[app].splitlines() if "RegisterMsgServer(" not in l and '"example.test/ledger/' not in l)+"\n"}
    mutated={**good,"app/edit.go":'package app\nimport pb "example.test/ledger/bankpb"\nfunc init() { pb.Msg_ServiceDesc.Methods=nil }\n'}
    cases.update(registered=good,deleted=removed,mutated=mutated)
    digests=lambda:{n:sha(b.read_bytes()) for n,b in bins.items()}
    result={"scope":"Two exact pinned TS literal inputs, a synthetic multi-package real protoc/gRPC project and two compiling runtime controls. No socket/listener. Original raw fallback calls are not equivalent to registered_implementation; we retain both independently. No coverage beyond unary generator 1.5.1 shapes, corpus module and explicit fresh server factory.","upstream":PIN,"binary_sha256":digests(),"versions":regeneration(),"go_dependency":"google.golang.org/grpc@v1.66.2","witness_sha256":sha((HERE/"witness_test.go").read_bytes()),"cases":{}}
    for name,files in cases.items():
        row={"source_sha256":{n:sha(s.encode()) for n,s in sorted(files.items())},"observed":run(files,bins,up)}
        if name in {"registered","deleted","mutated"}:
            row["http2_in_memory"]=go_runtime(name,files)
        for cls,z in row["observed"].items():
            if cls=="candidate":
                assert not z["fallback_or_adapter_direct_calls"]
                assert {e[0][2]+":"+e[2][2] for e in z["typed"]}==({"_Msg_Send_Handler:Send","_Msg_MultiSend_Handler:MultiSend"} if name=="registered" else set()),(name,z)
            else:
                assert not z["typed"],(name,z)
        if name=="original":
            assert len(row["observed"]["original"]["upstream_fallback_tag"])==2 and len(row["observed"]["original"]["fallback_or_adapter_direct_calls"])==2,row
        result["cases"][name]=row
        print(name, {k:(len(z["typed"]),len(z["upstream_fallback_tag"])) for k,z in row["observed"].items()}, row.get("http2_in_memory",""),flush=True)
    assert result["binary_sha256"]==digests()
    args.output.write_text(json.dumps(result,indent=2)+"\n")
if __name__=="__main__":
    main()
