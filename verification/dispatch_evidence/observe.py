#!/usr/bin/env python3
"""Compare typed framework dispatch on the original project graph, frozen baseline, and candidate."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent/"quality"))
from framework_matrix import PIN, read
DIR=HERE.parents[1]/"crates/indexer/tests/fixtures/dispatch_evidence"

def sha(b):return hashlib.sha256(b).hexdigest()

def java_runtime(source):
    with tempfile.TemporaryDirectory() as w:
        p=Path(w)
        (p/"Splitter.java").write_text(source)
        (p/"Witness.java").write_text("package com.example; public class Witness { public static void main(String[] args) {BaseIter it=new Splitter().make(); if(it.separatorStart(2)!=3)throw new AssertionError(); System.out.print(it.separatorStart(2));}}")
        compiler=["java","-m","jdk.compiler/com.sun.tools.javac.Main"]
        version=subprocess.check_output([*compiler,"-version"],text=True).strip()
        subprocess.run([*compiler,"-proc:none","-d",p,p/"Splitter.java",p/"Witness.java"],check=True,capture_output=True)
        value=subprocess.check_output(["java","-cp",p,"com.example.Witness"],text=True)
        assert value=="3"
        return {"source_sha256":sha(source.encode()),"compiler":version,"probe_sha256":sha((p/"Witness.java").read_bytes()),"dispatch":"new Splitter().make().separatorStart(2)","observed":value}

def run(filename,src,up,bins,label):
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w)
        env=dict(os.environ,HOME=str(tmp),XDG_CONFIG_HOME=str(tmp),SPANNERCG_NO_DAEMON="1",SPANNERCG_KERNEL="0",SPANNERCG_WORKERS="2",LLVM_PROFILE_FILE=str(tmp/"cli-%p.profraw"))
        repo=tmp/"repo";repo.mkdir();(repo/filename).write_text(src)
        result={}
        for key,b in [*bins.items(),("original",up/"dist/bin/codegraph.js")]:
            rust=key!="original"
            db=tmp/(key+".sqlite") if rust else repo/".spannercg/spannercg.db"
            cmd=[b,"--db",db,"--repo","sample","index",repo] if rust else ["node",b,"index",repo,"--quiet"]
            subprocess.run(cmd,env=env,check=True,capture_output=True,timeout=90)
            _,synth,_=read(db,rust)
            result[key]=sorted(synth.get(label, set()))
        return result

def main():
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument("upstream",type=Path);cli.add_argument("--baseline",type=Path,required=True);cli.add_argument("--binary",type=Path,required=True);cli.add_argument("--out",type=Path,required=True)
    opt=cli.parse_args();up=opt.upstream.resolve();bins={"baseline":opt.baseline.resolve(),"candidate":opt.binary.resolve()}
    assert subprocess.check_output(["git","-C",up,"rev-parse","HEAD"],text=True).strip()==PIN
    originals=json.loads(subprocess.check_output(["node",HERE.parent/"quality/original_fixtures.cjs",up,"--framework-integration"]))
    f=(DIR/"main.dart").read_text();j=(DIR/"Splitter.java").read_text()
    assert any(x["files"]=={"main.dart":f} for x in originals) and any(x["files"]=={"Splitter.java":j} for x in originals)
    cases=[("flutter","main.dart",f,"flutter-build",True),("java","Splitter.java",j,"interface-impl",True),
           ("foreign-sdk","main.dart",f.replace("package:flutter/material.dart","package:other/material.dart"),"flutter-build",False),
           ("other-receiver","main.dart",f.replace("setState(()","other.setState(()"),"flutter-build",False),
           ("different-base","Splitter.java",j.replace("new BaseIter()","new OtherBase()"),"interface-impl",False),
           ("wrong-signature","Splitter.java",j.replace("int separatorStart(int start) {","int separatorStart(long start) {"),"interface-impl",False)]
    digest=lambda:{k:sha(p.read_bytes()) for k,p in bins.items()}
    result={"scope":"Selected static edge sets grouped by metadata.synthesizedBy; compare complete natural endpoint ranges+kind. Decoys are parser inputs, not assumed compiling applications. No Dart SDK or Flutter event loop was exercised.","upstream":PIN,"binary_sha256":digest(),"java_runtime":java_runtime(j),"cases":{}}
    for key,file,s,tag,positive in cases:
        observed=run(file,s,up,bins,tag)
        if positive:
            assert len(observed["candidate"])==1 and observed["candidate"]==observed["original"] and not observed["baseline"],(key,observed)
        else:
            assert not observed["candidate"],(key,observed)
        result["cases"][key]={"sha256":sha(s.encode()),"literal":positive,"tag":tag,"observed":observed}
        print(key,{k:len(e) for k,e in observed.items()},flush=True)
    assert digest()==result["binary_sha256"]
    opt.out.write_text(json.dumps(result,indent=2)+"\n")
if __name__=="__main__":main()
