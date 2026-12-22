#!/usr/bin/env python3
"""Compare the two public CLIs on a pinned real git tree and an unchanged subtree."""
import argparse
import collections
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tarfile

UPSTREAM = "0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
PROJECT = "f8a0bbff584dd5c055d02b44dff6852efa7d3f27"
REPO = "codeweave-e2e"
SCOPES = {"full": (), "scoped": ("crates/core",)}
HERE = Path(__file__).resolve().parent
def sha(data):
    return hashlib.sha256(data).hexdigest()
def git(repo, *args):
    return subprocess.check_output(["git","-C",repo,*args])
def prepare(src, work):
    for scope, paths in SCOPES.items():
        w=work/scope
        w.mkdir(parents=True,exist_ok=False)
        data=git(src,"archive",PROJECT,*paths)
        with tarfile.open(fileobj=io.BytesIO(data)) as archive:
            for m in archive:
                if not (m.isfile() or m.isdir()) or Path(m.name).is_absolute() or ".." in Path(m.name).parts:
                    raise ValueError(f"unsupported archive entry: {m.name}")
                archive.extract(m,w/"input",filter="data")
        for dst in ("working-original","working-port"):
            shutil.copytree(w/"input",w/dst)
def manifest(src):
    out={}
    for path in sorted(src.rglob("*")):
        if path.is_file():
            d=path.read_bytes()
            out[path.relative_to(src).as_posix()]=(len(d),sha(d))
    raw=json.dumps(out,separators=(",",":"),sort_keys=True).encode()
    return {"files":len(out),"bytes":sum(v[0] for v in out.values()),"sha256_path_size_sha256_map":sha(raw)}
def run(cmd,env,seconds=300):
    try:
        p=subprocess.run(cmd,capture_output=True,env=env,timeout=seconds)
        return p.returncode,p.stdout,p.stderr
    except subprocess.TimeoutExpired as e:
        return 124,e.stdout or b"",e.stderr or b""
def load_graph(path,port):
    with sqlite3.connect(path.resolve().as_uri()+"?mode=ro",uri=True) as db:
        if port:
            ns="select id,path,kind,name,start_line,end_line from node where repo=?"
            es="select src,dst,kind,line,col from edge where repo=?"
            args=(REPO,)
        else:
            ns="select id,file_path,kind,name,start_line,end_line from nodes"
            es="select source,target,kind,line,col from edges"
            args=()
        nodes={r[0]:r[1:] for r in db.execute(ns,args)}
        dangling=0; sites=set();counts=collections.Counter()
        for src,dst,k,line,col in db.execute(es,args):
            counts[k]+=1
            if src not in nodes or dst not in nodes:
                dangling+=1;continue
            sites.add((nodes[src],k,nodes[dst],line or 0,col or 0))
        return set(nodes.values()),sites,dict(counts),dangling
def compare(left,right):
    return {"reference":len(left),"port":len(right),"shared":len(left&right),"only_reference":len(left-right),"only_port":len(right-left)}
def graph(w):
    a,e,ac,ad=load_graph(w/"working-original/.spannercg/spannercg.db",False)
    b,f,bc,bd=load_graph(w/"graph.sqlite",True)
    result={"declarations":compare(a,b),"raw_edge_rows":{"reference":ac,"port":bc},"unresolved_endpoint_rows":{"reference":ad,"port":bd}}
    for name,pred in (("all",lambda r:True),("cross_file",lambda r:r[0][0]!=r[2][0]),("cross_file_calls",lambda r:r[1]=="calls" and r[0][0]!=r[2][0]),("cross_file_references",lambda r:r[1]=="references" and r[0][0]!=r[2][0])):
        x={s for s in e if pred(s)};y={s for s in f if pred(s)}
        result[name]={"identity_and_kind":compare({s[:3] for s in x},{s[:3] for s in y}),"including_site":compare(x,y),"examples_reference_only":sorted(x-y)[:2],"examples_port_only":sorted(y-x)[:2]}
    # These are manually inspected public lines in the selected commit. Edge-line
    # numbers are expression starts, not necessarily the method token within it.
    prefix="crates/core/src/"
    controls=[
        ("init-migration",True,"store.rs","init",98,"source_text.rs","migrate","source_text::migrate"),
        ("imported-walk",True,"query.rs","traversal",310,"graph.rs","walk","walk("),
        ("explore-imported-walk",True,"query.rs","explore",458,"graph.rs","walk","walk("),
        ("string-not-store",False,"affected.rs","affected",68,"store.rs","replace","as_str()"),
    ]
    records=[]
    for label,expected,pa,na,line,pb,nb,snippet in controls:
        text=(w/"input"/(prefix+pa)).read_text().splitlines()
        source="\n".join(text[line-1:line+5])
        if snippet not in source: raise ValueError((label,source))
        def present(sites):
            return any(r[0][0]==prefix+pa and r[0][2]==na and r[2][0]==prefix+pb and r[2][2]==nb and r[1]=="calls" and r[3]==line for r in sites)
        records.append(dict(name=label,expected=expected,reference=present(e),port=present(f),source=f"{prefix}{pa}:{line}",target=f"{prefix}{pb}::{nb}",evidence=source))
    result["source_controls"]=records
    return result
def recursively(value):
    if isinstance(value,dict):
        yield value
        for item in value.values():
            yield from recursively(item)
    elif isinstance(value,list):
        for item in value: yield from recursively(item)
def queries(w,original,port,env):
    out={}
    for nm,cmd in (("reference",original),("port",port)):
        rows={}
        for name,arg in (("query",["query","looks_generated","--limit","5"]),("explore",["explore","looks_generated","--max-files","4"]),("callees",["callees","init","--limit","40"]),("affected",["affected","crates/core/src/store.rs","--filter","**/tests/*.rs"])):
            opts=["-p",w/"working-original"] if nm=="reference" else []
            opts+=(["--json"] if nm=="port" or name!="explore" else ["--no-daemon"])
            code,raw,err=run([*cmd,*arg,*opts],env)
            data=raw.decode(errors="replace")
            row={"exit":code}
            if code: row["error"]=err.decode(errors="replace")[-350:]
            elif name=="explore":
                row["contains_selected_path"]="crates/core/src/search.rs" in data
                row["contains_definition_source"]="fn looks_generated(" in data
            else:
                value=json.loads(raw)
                if name=="affected":row["affected_tests"]=sorted(value["affectedTests"])
                else:
                    targets={(v["filePath"],v["name"],v["startLine"]) for v in recursively(value) if {"filePath","name","startLine"}<=v.keys()}
                    want=("crates/core/src/search.rs","looks_generated",150) if name=="query" else ("crates/core/src/source_text.rs","migrate",28)
                    row["returned_expected_declaration"]=want in targets
                    row["declared_targets"]=sorted(targets)[:20]
            rows[name]=row
        out[nm]=rows
    return out
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("reference",type=Path);p.add_argument("source_git",type=Path)
    p.add_argument("binary",type=Path);p.add_argument("work",type=Path);p.add_argument("--out",type=Path,required=True)
    p.add_argument("--strict",action="store_true",help="also require all hand-checked positive and negative port graph and impact controls")
    a=p.parse_args();up=a.reference.resolve();src=a.source_git.resolve();binary=a.binary.resolve();w=a.work.resolve()
    if git(up,"rev-parse","HEAD").decode().strip()!=UPSTREAM: raise ValueError("wrong reference")
    prepare(src,w)
    home=w/"home";home.mkdir()
    env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home),SPANNERCG_KERNEL="0",SPANNERCG_NO_DAEMON="1",SPANNERCG_NO_WATCH="1",SPANNERCG_WORKERS="1")
    basic=[];strict=[]
    report={"input_commit":PROJECT,"upstream":UPSTREAM,"binary_sha256":sha(binary.read_bytes()),"null_coordinate":"missing site line/column normalized to zero","graph_identity":"file, kind, name, declaration start/end lines; kind and both endpoints; sites additionally (line,column). Set not multiset, unresolved endpoints omitted but counted.","scopes":{}}
    for scope,subpaths in SCOPES.items():
        d=w/scope;u=["node",up/"dist/bin/codegraph.js"];b=[binary,"--db",d/"graph.sqlite","--repo",REPO]
        row={"manifest":manifest(d/"input"),"git_tree":git(src,"rev-parse",PROJECT+":"+(subpaths[0] if subpaths else "")).decode().strip(),"initial":{}};report["scopes"][scope]=row
        for name,cmd in (("reference",[*u,"index",d/"working-original","--quiet","--store-source"]),("port",[*b,"index",d/"working-port","--store-source"])):
            code,raw,err=run(cmd,env)
            item={"exit":code};row["initial"][name]=item
            if code:basic.append(f"{scope}: {name} index failed");item["error"]=err.decode(errors="replace")[-350:]
            elif name=="port":
                pub=json.loads(raw);item.update({k:pub.get(k) for k in ("files","nodes","published","parseRecoveryFiles","parseRecoveryPaths","reused","extracted")})
                if not pub.get("published"):basic.append(f"{scope}: not published")
        if any(x["exit"] for x in row["initial"].values()):continue
        row["graph"]=graph(d)
        if not row["graph"]["declarations"]["shared"]:basic.append(f"{scope}: vacuous graph")
        for case in row["graph"]["source_controls"]:
            if case["port"]!=case["expected"]:strict.append(f"{scope}: "+case["name"])
        # Same source-backed changed-file control on both the full and narrowed tree.
        test_path="crates/core/tests/graph_store.rs"
        test_src=(d/"input"/test_path).read_text().splitlines()
        assert "Store" in test_src[0] and "use cg_core::" in test_src[0] and "Store::memory()" in test_src[51]
        impact={"changed":"crates/core/src/store.rs","expected_test":test_path,
                "test_sha256":sha((d/"input"/test_path).read_bytes()),"import_line":1,"use_line":52}
        for name,cmd in (("reference",u),("port",b)):
            opts=["-p",d/"working-original"] if name=="reference" else []
            rc,raw,_=run([*cmd,"affected",impact["changed"],"--filter","**/tests/*.rs","--json",*opts],env)
            tests=sorted(json.loads(raw)["affectedTests"]) if not rc else []
            impact[name]={"exit":rc,"tests":tests,"found":test_path in tests}
            if rc:basic.append(scope+":"+name+":impact command failed")
        row["test_impact"]=impact
        if not impact["port"]["found"]:strict.append(scope+": source-confirmed Store integration test missing from affected")
        if scope=="scoped":
            row["queries"]=queries(d,u,b,env)
            for name,res in row["queries"].items():
                for key,x in res.items():
                    if x["exit"]:basic.append(name+":"+key+":exit")
                    elif key in ("query","callees") and not x["returned_expected_declaration"]:basic.append(name+":"+key+":missing declared symbol")
                    elif key=="explore" and not (x["contains_selected_path"] and x["contains_definition_source"]):basic.append(name+":explore returned no selected source")
    report.update(completed=not basic,execution_failures=basic,source_truth_pass=not(basic or strict),source_truth_failures=strict)
    a.out.write_text(json.dumps(report,indent=2)+"\n")
    print(json.dumps({k:report[k] for k in ("completed","execution_failures","source_truth_pass","source_truth_failures")}))
    return bool(basic or a.strict and strict)
if __name__=="__main__":
    raise SystemExit(main())
