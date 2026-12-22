#!/usr/bin/env python3
"""Paired physical site evidence. A differently typed candidate is never a matching method."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tempfile

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[1]
spec=importlib.util.spec_from_file_location("mobile",HERE.parent/"native_mobile/observe.py")
mobile=importlib.util.module_from_spec(spec)
spec.loader.exec_module(mobile)
CASES={
    "expo-platforms":("android/BatteryModule.kt","getBatteryLevelAsync","AsyncFunction",5,26,2),
    "rn-legacy":("RNThing.m","uniquePingMethod","RCT_EXPORT_METHOD",3,18,3),
}
KIND="native_registration_site"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def dictionaries(x):
    if isinstance(x,dict):
        yield x
        for v in x.values():
            yield from dictionaries(v)
    elif isinstance(x,list):
        for v in x:
            yield from dictionaries(v)


def run(files,bins,original,name):
    with tempfile.TemporaryDirectory() as work:
        w=Path(work)
        home=w/"home"
        home.mkdir()
        src=w/"src"
        for k,s in files.items():
            f=src/k
            f.parent.mkdir(parents=True,exist_ok=True)
            f.write_text(s)
        env=dict(os.environ, HOME=str(home),XDG_CONFIG_HOME=str(home),SPANNERCG_KERNEL="0",
                 SPANNERCG_NO_DAEMON="1",SPANNERCG_WORKERS="1",LLVM_PROFILE_FILE=str(w/"%p-%m.profraw"))
        def cli(cmd):
            return subprocess.check_output(cmd,env=env,stderr=subprocess.PIPE,timeout=90)
        result={}
        for role,exe in [*bins.items(),("upstream",original)]:
            if role=="upstream":
                cli(["node",exe,"index",src,"--quiet"])
                db=src/".spannercg/spannercg.db"
            else:
                db=w/(role+".sqlite")
                cli([exe,"--db",db,"--repo","sample","index",src])
            graph,_,nodes=mobile.read(db,role!="upstream")
            row={"matchingPhysicalSymbols":sorted(n for n in nodes if n[2]==name),
                 "crossFileEdges":sorted(e for e in graph if e[0][0]!=e[2][0])}
            if role!="upstream":
                with sqlite3.connect(db.resolve().as_uri()+"?mode=ro",uri=True) as conn:
                    facts=[json.loads(s) for s, in conn.execute("select data from file")]
                sites=[(f["path"],n) for f in facts for n in f["nodes"] if n["kind"]==KIND]
                ids={n["id"] for _,n in sites}
                incidents=[(e["kind"],e["source"] in ids,e["target"] in ids)
                           for f in facts for e in f["edges"] if e["source"] in ids or e["target"] in ids]
                assert all(x==("contains",False,True) for x in incidents) and len(incidents)==len(sites)
                q=json.loads(cli([exe,"--db",db,"--repo","sample","query",name,"-k",KIND,"-j"]))
                hits=[d for d in dictionaries(q) if d.get("kind")==KIND and d.get("name")==name]
                assert len(hits)==len(sites), (role,q,sites)
                row["siteQueryHits"]=len(hits)
                compat=json.loads(cli([exe,"--db",db,"--repo","sample","query",name,"-k",KIND,"-p",src,"-j"]))
                compat_hits=[d for d in dictionaries(compat) if d.get("kind")==KIND and d.get("name")==name]
                assert len(compat_hits)==len(sites), (role,compat,sites)
                row["localCompatibilitySiteQueryHits"]=len(compat_hits)
                row["sites"]=[{"file":p,"name":n["name"],"range":[n["startLine"],n["startColumn"],n["endLine"],n["endColumn"]],
                               "metadata":n["metadata"]} for p,n in sites]
                row["candidateIncidentEdgeKinds"]=[v[0] for v in incidents]
            result[role]=row
        return result


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--upstream",required=True,type=Path)
    parser.add_argument("--before",required=True,type=Path)
    parser.add_argument("--after",required=True,type=Path)
    parser.add_argument("--out",required=True,type=Path)
    a=parser.parse_args()
    up=a.upstream.resolve()
    assert subprocess.check_output(["git","-C",up,"rev-parse","HEAD"],text=True).strip()==mobile.PIN
    literal=json.loads(subprocess.check_output(["node",HERE.parent/"quality/original_fixtures.cjs",up,"--native-and-app"]))
    result={}
    with tempfile.TemporaryDirectory() as temp:
        w=Path(temp)
        bins={}
        for role,bin in [("before",a.before),("after",a.after)]:
            bins[role]=w/role
            shutil.copy2(bin,bins[role])
        for key,(path,name,syntax,line,col,nres) in CASES.items():
            raw=json.loads((ROOT/"crates/indexer/tests/fixtures/native_mobile"/(key+".json")).read_text())
            test,=[c["test"] for c in literal if c["files"]==raw]
            rows={}
            variants={"raw":raw,"authenticated-source-control":mobile.enriched(key,raw)}
            neg=dict(raw)
            if syntax=="AsyncFunction":
                neg[path]=neg[path].replace('("getBatteryLevelAsync")',"(dynamicName)")
            else:
                neg[path]=neg[path].replace("RCT_EXPORT_METHOD(","// RCT_EXPORT_METHOD(")
            variants["authored-negative"]=neg
            for tag,files in variants.items():
                data=run(files,bins,up/"dist/bin/codegraph.js",name)
                after=data["after"]
                if tag=="raw":
                    st,=after["sites"]
                    assert st["range"]==[line,col,line,col+len(name)] and st["file"]==path
                    assert st["metadata"]["registrationVerified"] is False and st["metadata"]["syntax"]==syntax
                    assert not data["before"]["sites"]
                    raw_method=(path,"method",name,line,line)
                    original_edges=[e for e in data["upstream"]["crossFileEdges"] if e[1]=="calls" and raw_method in [e[0],e[2]]]
                    assert len(original_edges)==nres and all(e not in after["crossFileEdges"] for e in original_edges)
                    data["unmatchedOriginalMethodCalls"]=original_edges
                else:
                    assert not after["sites"]
                    if tag=="authenticated-source-control":
                        assert any(n[:3]==(path,"method",name) for n in after["matchingPhysicalSymbols"])
                    else:
                        assert not any(n[:3]==(path,"method",name) for n in after["matchingPhysicalSymbols"])
                rows[tag]={"fileSha256":{k:digest(v.encode()) for k,v in files.items()},"observations":data}
            result[key]={"pinnedOriginalTest":test,"variants":rows}
        hashes={k:digest(p.read_bytes()) for k,p in bins.items()}
    a.out.write_text(json.dumps({"scope":"Three real CLI executions per project. Syntax site != registered method. Five raw original pairs remain unmatched as calls; separately authored controls are not literal strict matches. No SDK or fixture code executed.","upstream":mobile.PIN,"binarySha256":hashes,"cases":result},indent=2)+"\n")
    print("Two exact raw sites; five strict original calls remain unmatched. Registered controls replace sites with methods; negatives abstain.")

if __name__=="__main__":
    main()
