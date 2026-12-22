#!/usr/bin/env python3
"""Materialize natural witnesses (not just cardinalities) for all 81 pinned projects."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
from framework_matrix import HERE, PIN, read

def collect(up,binary):
    assert subprocess.check_output(["git","-C",up,"rev-parse","HEAD"],text=True).strip()==PIN
    result=[]
    for group,flag,expected in [("synthesis","--all-static",45),("framework","--framework-integration",22),("app","--native-and-app",14)]:
        cases=json.loads(subprocess.check_output(["node",HERE/"original_fixtures.cjs",up,flag]))
        if len(cases)!=expected: raise ValueError(f"{group} project count changed")
        for t in cases:
            with tempfile.TemporaryDirectory() as td:
                w=Path(td); home=w/"home";home.mkdir();root=w/"src";root.mkdir()
                digests={}
                for name,text in t["files"].items():
                    p=root/name;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(text)
                    digests[name]=hashlib.sha256(text.encode()).hexdigest()
                env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home),SPANNERCG_KERNEL="0",SPANNERCG_NO_DAEMON="1",SPANNERCG_NO_WATCH="1",SPANNERCG_WORKERS="1")
                row=dict(group=group,suite=t["suite"],test=t["test"],source_sha256=digests)
                db=w/"port.sqlite"
                for name,cmd in [("reference",["node",up/"dist/bin/codegraph.js","index",root,"--quiet"]),("port",[binary,"--db",db,"--repo","sample","index",root])]:
                    try: rc=subprocess.run(cmd,capture_output=True,env=env,timeout=60).returncode
                    except subprocess.TimeoutExpired: rc=124
                    row[name+"_exit"]=rc
                if row["reference_exit"]: raise ValueError(("reference index failed",t["test"]))
                g,labels,_=read(root/".spannercg/spannercg.db",False)
                port,port_labels,_=read(db,True) if row["port_exit"]==0 else (set(),{},set())
                if group=="synthesis":
                    domains={k:(v,port_labels.get(k,set())) for k,v in labels.items()}
                else:
                    domains={"cross_file":({e for e in g if e[0][0]!=e[2][0]},{e for e in port if e[0][0]!=e[2][0]}),
                             "route_out":({e for e in g if e[0][1]=="route" and e[1]!="contains"},{e for e in port if e[0][1]=="route" and e[1]!="contains"}),
                             "reference_synthesis":(set().union(*labels.values()),set().union(*port_labels.values()))}
                row["witnesses"]={k:{"reference":sorted(v),"matched":sorted(v&port),"labelled_or_domain_extras":sorted(p-g)}
                                  for k,(v,p) in sorted(domains.items())}
                result.append(row)
    return dict(reference=PIN,binary_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),identity="natural src/dst declaration (file,kind,name,start,end), relationship kind. Match does not require same tag, site or metadata. Domains overlap.",cases=result)
def canon(records):
    return {json.dumps(r,separators=(",",":")) for r in records}
def key(r):
    return r["group"],r["suite"],r["test"]
def compare(a,b):
    if a["reference"]!=PIN or b["reference"]!=PIN:raise ValueError("unrecognized pin")
    first={key(r):r for r in a["cases"]};last={key(r):r for r in b["cases"]}
    if len(first)!=81 or first.keys()!=last.keys():raise ValueError("case set changed")
    result=[];lost=0;added=0;downgraded=[]
    for k in sorted(first):
        old,new=first[k], last[k]
        if old["source_sha256"]!=new["source_sha256"] or old["witnesses"].keys()!=new["witnesses"].keys():raise ValueError((k,"changed input/domains"))
        if old["port_exit"]==0 and new["port_exit"]!=0:downgraded.append(k)
        for domain,v in old["witnesses"].items():
            w=new["witnesses"][domain]
            if canon(v["reference"])!=canon(w["reference"]):raise ValueError((k,domain,"reference graph changed"))
            was,now=canon(v["matched"]),canon(w["matched"])
            if was==now:continue
            lose=sorted(was-now);gain=sorted(now-was);lost+=len(lose);added+=len(gain)
            result.append(dict(case=k,domain=domain,lost=[json.loads(i) for i in lose],gained=[json.loads(i) for i in gain]))
    return dict(reference=PIN,baseline_binary_sha256=a["binary_sha256"],candidate_binary_sha256=b["binary_sha256"],cases=81,regressed_index=downgraded,lost_witness_domain_pairs=lost,gained_witness_domain_pairs=added,changes=result,regression_pass=not(lost or downgraded),caution="Domains overlap. A lost reference witness can be source-invalid; report it and adjudicate separately rather than hiding it. Empty unchanged is not proof of correctness.")
def main():
    p=argparse.ArgumentParser(description=__doc__);sub=p.add_subparsers(dest="action",required=True)
    s=sub.add_parser("collect");s.add_argument("upstream",type=Path);s.add_argument("binary",type=Path)
    s=sub.add_parser("compare");s.add_argument("old",type=Path);s.add_argument("new",type=Path)
    p.add_argument("--out",type=Path,required=True)
    a=p.parse_args()
    res=collect(a.upstream.resolve(),a.binary.resolve()) if a.action=="collect" else compare(json.loads(a.old.read_text()),json.loads(a.new.read_text()))
    a.out.write_text(json.dumps(res,separators=(",",":"))+"\n")
    print("cases",len(res["cases"]) if isinstance(res["cases"],list) else res["cases"], "passed",res.get("regression_pass","collection only"))
    return res.get("regression_pass") is False
if __name__=="__main__": raise SystemExit(main())
