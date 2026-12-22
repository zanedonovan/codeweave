#!/usr/bin/env python3
"""Public CLI evidence, independent of the original-body adapter and compiler diagnosis."""
import argparse,hashlib,json,os,subprocess,tempfile
from pathlib import Path
from compile_csharp import FIX
def query(cli,source,filename,caller):
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w);repo=tmp/"repo";repo.mkdir();(repo/filename).write_text(source)
        # A retained baseline may be LLVM-instrumented; never dirty the caller checkout.
        def q(argv):return json.loads(subprocess.check_output(argv,text=True,env={**os.environ,"LLVM_PROFILE_FILE":str(tmp/"profile-%p.profraw")}))
        pre=[cli,"--db",tmp/"db.sqlite","--repo","sample"]
        q([*pre,"index",repo]);out=q([*pre,"callees",caller,"--file",filename])
        assert out["root"]["name"]==caller and not out["truncated"]
        nodes={n["id"]:n for n in out["nodes"]}
        def describe(n):return [n[k] for k in ("filePath","kind","qualifiedName","startLine","endLine")]
        result=[[describe(out["root"]),e["kind"],describe(nodes[e["to"]["id"]]),e["line"],e["column"]]
                for e in out["edges"] if e["from"]["id"]==out["root"]["id"]]
        if filename=="main.dart" and "Widget(3);" in source:
            x=q([*pre,"impact","Widget","--file",filename,"--depth","1"])
            assert x["root"]["kind"]=="class" and not x["truncated"]
            refs={n["id"]:n for n in x["nodes"]}
            result+= [[describe(refs[e["from"]["id"]]),e["kind"],describe(x["root"]),e["line"],e["column"]]
                for e in x["edges"] if e["kind"]=="instantiates" and e["from"]["id"] in refs and refs[e["from"]["id"]]["qualifiedName"]=="run"]
        return [json.loads(e) for e in sorted({json.dumps(x) for x in result})]
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--binary",required=True,type=Path);p.add_argument("--baseline",required=True,type=Path);p.add_argument("--output",required=True,type=Path);a=p.parse_args()
    candidates={"baseline":a.baseline.resolve(),"candidate":a.binary.resolve()}
    result={"scope":"Root- and path-qualified direct public callees; class instantiation inspected separately via impact. Compare precisely identified members only; not a runtime trace. Compiler and unchanged body receipts separately recorded.","binary_sha256":{n:hashlib.sha256(b.read_bytes()).hexdigest() for n,b in candidates.items()},"cases":{}}
    inputs=[]
    for stem, targets in [("swift-factory",["Foo::draw"]),("swift-args",["Foo::draw","Foo::render"]),("swift-miss",[]),("dart-static",["Bar::doIt"]),("dart-named",["Foo::ship"]),("dart-inherit",["Base::render"]),("dart-ctor",["Bar::doIt"]),("dart-allocate",["Widget"]),("dart-miss",[])]:
        lang=stem.split("-")[0];ext="."+lang;fname="Main.swift" if lang=="swift" else "main.dart"
        inputs.append((stem,(FIX/(stem+ext)).read_text(),fname,"runCaller" if lang=="swift" else "run",set(targets),{"draw","render","doIt","ship","Widget","onlyOther"}))
    for k,target,am in [("create","Foo::Bar","public"),("config","Foo::Build","internal")]:
        raw=(FIX/f"csharp-{k}.cs").read_text();corrected=(FIX/f"csharp-{k}-accessible.cs").read_text()
        for v,src,ok in [("literal",raw,False),("member_accessible_only",corrected.replace(am+" static Foo","static Foo"),False),("factory_accessible_only",corrected.replace(am+" void","void"),False),("repaired",corrected,True)]:
            inputs.append((k+"-"+v,src,"Main.cs","Run",{target} if ok else set(),{"Bar","Build"}))
    for key,src,path,caller,wanted,observed_names in inputs:
        observations={n:[e for e in query(b,src,path,caller) if e[1] in ("calls","instantiates") and e[2][2].split("::")[-1] in observed_names] for n,b in candidates.items()}
        for edge in observations["candidate"]:
            assert edge[0][0]==path and edge[2][0]==path and edge[1]==("instantiates" if key=="dart-allocate" else "calls"),(key,edge)
        assert {e[2][2] for e in observations["candidate"]}==wanted,(key,observations,wanted)
        result["cases"][key]={"source_sha256":hashlib.sha256(src.encode()).hexdigest(),"observed":observations}
    a.output.write_text(json.dumps(result,indent=2)+"\n")
if __name__=="__main__":main()
