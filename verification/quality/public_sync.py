#!/usr/bin/env python3
"""Real pinned public project: both CLIs and MCPs, then edit → sync versus fresh full rebuild per engine."""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tarfile
import tempfile

from check_reference import PIN
from public_mcp import query_phase
from run_reference import digest

PUBLIC="f8a0bbff584dd5c055d02b44dff6852efa7d3f27"
URL="https://github.com/zanedonovan/codeweave"
EDIT="crates/core/src/search.rs"
EDIT_SHA="6446499a942122e26bd06abd6be1970a8c30249a41f1e04574cb91b5dc1a164b"
OLD="looks_generated"
NEW="artifact_path_probe_qa"
REPO="codeweave-e2e"


def json_key(row):
    return json.dumps(row,ensure_ascii=False,separators=(",",":"))


def graph(path, original):
    """Compare native multiset semantics; storage IDs, indexing timestamps and engine-specific caches are not semantic."""
    with sqlite3.connect(path.resolve().as_uri()+"?mode=ro",uri=True) as db:
        db.execute("BEGIN")
        if original:
            files=list(db.execute("SELECT path,language,content_hash FROM files"))
            nodes=db.execute("SELECT id,file_path,kind,name,qualified_name,start_line,end_line FROM nodes")
        else:
            files=[(p,lang,json.loads(data)["contentHash"]) for p,lang,data in db.execute(
                "SELECT path,language,data FROM file WHERE repo=?",(REPO,))]
            nodes=db.execute("SELECT id,path,kind,name,qname,start_line,end_line FROM node WHERE repo=?",(REPO,))
        identities={row[0]:row[1:] for row in nodes}
        sql="SELECT source,target,kind,line,col,provenance FROM edges" if original else (
            "SELECT src,dst,kind,line,col,provenance FROM edge WHERE repo=?")
        edges=Counter()
        for src,dst,*typ in db.execute(sql,() if original else (REPO,)):
            if src not in identities or dst not in identities:
                raise ValueError("published edge has no local endpoint")
            edges[json_key([identities[src],*typ,identities[dst]])]+=1
        return {"files":Counter(map(json_key,files)), "nodes":Counter(map(json_key,identities.values())),"edges":edges}


def counts(rows):
    h=hashlib.sha256()
    for key,n in sorted(rows.items()):
        h.update(json_key([key,n]).encode()+b"\n")
    return {"count":sum(rows.values()),"sha256":h.hexdigest()}


def compare(a,b):
    if set(a)!=set(b):raise ValueError("missing graph categories")
    out={}
    for name in sorted(a):
        left,right=a[name],b[name]
        extra,missing=left-right,right-left
        out[name]={"incremental":counts(left),"fresh":counts(right),"common":sum((left & right).values()),
                   "incremental_only":sum(extra.values()),"fresh_only":sum(missing.values()),
                   "first_incremental_only":json.loads(min(extra)) if extra else None,
                   "first_fresh_only":json.loads(min(missing)) if missing else None,
                   "equal":left==right}
    return out


def archive(source,path):
    with path.open("wb") as file:
        subprocess.run(["git","-C",source,"archive","--format=tar",PUBLIC],stdout=file,check=True)
    with tarfile.open(path) as tar:
        paths={}
        for m in tar:
            f=Path(m.name)
            if f.is_absolute() or ".." in f.parts or not (m.isfile() or m.isdir()):
                raise ValueError("input must be a regular-file/directory public tree")
            if m.isfile():
                if m.name in paths:raise ValueError("duplicate public path")
                paths[m.name]=hashlib.sha256(tar.extractfile(m).read()).hexdigest()
    if paths.get(EDIT)!=EDIT_SHA:raise ValueError("edit no longer matches pinned source bytes")
    return paths


def apply_edit(root):
    path=root/EDIT;before=path.read_bytes()
    if hashlib.sha256(before).hexdigest()!=EDIT_SHA or before.count(OLD.encode())!=2 or NEW.encode() in before:
        raise ValueError("edit provenance or original definition/use site changed")
    path.write_bytes(before.replace(OLD.encode(),NEW.encode()))
    return digest(path)


def exercise(root,binary,original,tar_path,is_original,env,log):
    root.mkdir()
    def checkout(which):
        project=root/which
        project.mkdir()
        with tarfile.open(tar_path) as tar:tar.extractall(project,filter="data")
        return project
    def path_db(project):
        return project/".spannercg/spannercg.db" if is_original else root/(project.name+".sqlite")
    def run(action,project):
        cmd=([*original,action,project,"--quiet"] if is_original else
             [binary,"--db",path_db(project),"--repo",REPO,action,project])
        with log.open("ab") as stream:
            subprocess.run(cmd,cwd=project,env=env,stdout=stream,stderr=subprocess.STDOUT,timeout=240,check=True)
    def queries(project,name,absent):
        return query_phase(binary,original,project,path_db(project),REPO,is_original,name,absent,env,log)
    project=checkout("incremental");run("index",project)
    baseline=queries(project,OLD,NEW)
    after=apply_edit(project);run("sync",project)
    updated=queries(project,NEW,OLD)
    fresh=checkout("fresh")
    if apply_edit(fresh)!=after:raise ValueError("edited trees differ")
    run("index",fresh)
    clean=queries(fresh,NEW,OLD)
    delta=compare(graph(path_db(project),is_original),graph(path_db(fresh),is_original))
    return {"before":baseline,"after_sync":updated,"fresh":clean,"edited_file_sha256":after,
            "incremental_vs_fresh":delta,"pass":all(x["pass"] for x in (baseline,updated,clean)) and
            all(r["equal"] for r in delta.values())}


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for key in ("binary","upstream","source","out"):
        parser.add_argument("--"+key,type=Path,required=True)
    opt=parser.parse_args()
    binary, up, source, out=(p.resolve() for p in (opt.binary,opt.upstream,opt.source,opt.out))
    expected=digest(binary)
    if subprocess.check_output(["git","-C",up,"rev-parse","HEAD"],text=True).strip()!=PIN:
        raise ValueError("wrong original revision")
    subprocess.run(["git","-C",up,"diff","--quiet","HEAD","--"],check=True)
    if subprocess.check_output(["git","-C",source,"rev-parse","--verify",PUBLIC+"^{commit}"],text=True).strip()!=PUBLIC:
        raise ValueError("wrong public project revision")
    node=shutil.which("node")
    if not node:raise ValueError("no node runtime")
    with tempfile.TemporaryDirectory(prefix="codeweave-public-graph-") as directory:
        root=Path(directory);tar=root/"frozen.tar";paths=archive(source,tar)
        report={"public_repo":URL,"public_commit":PUBLIC,"reference_commit":PIN,"binary_sha256":expected,
                "archive_regular_files":len(paths),"tracked_path_content_sha256":hashlib.sha256(json_key(sorted(paths.items())).encode()).hexdigest(),
                "edit":{"file":EDIT,"old":OLD,"new":NEW,"definition":150,"call_site":147,"before":EDIT_SHA},
                "scope":"Two fresh complete tracked-source trees per engine; no project build, Google service or model. "
                        "Search compares matching name/kind/path/row and bounded native node/caller witnesses. "
                        "Within each engine compare full multiplicities: file path/language/content hash; symbol path/kind/name/"
                        "qualified-name/start/end; edge endpoints/kind/site/provenance. Not semantic equivalence between engines, "
                        "nor equality of transient IDs, metadata, source-retention policy, caches or every query.","engines":{}}
        for engine in ("original","rust"):
            home=root/("home-"+engine);home.mkdir();log=root/(engine+".log")
            env={"HOME":str(home),"XDG_CONFIG_HOME":str(home),"PATH":str(Path(node).parent)+os.pathsep+os.defpath,
                 "SPANNERCG_KERNEL":"0","SPANNERCG_NO_WATCH":"1","SPANNERCG_NO_DAEMON":"1","SPANNERCG_WORKERS":"1",
                 "SPANNERCG_MCP_TOOLS":"search,node","LLVM_PROFILE_FILE":str(root/"%p.profraw")}
            try:
                result=exercise(root/engine,binary,[node,up/"dist/bin/codegraph.js"],tar,engine=="original",env,log)
            except (OSError,ValueError,KeyError,IndexError,subprocess.SubprocessError) as e:
                result={"pass":False,"error":str(e).replace(str(root),"$TMP"),
                        "tail":log.read_text(errors="replace")[-1400:].replace(str(root),"$TMP") if log.exists() else None}
            report["engines"][engine]=result
        if digest(binary)!=expected:raise ValueError("candidate bytes changed")
        report["pass"]=all(e["pass"] for e in report["engines"].values())
        out.write_text(json.dumps(report,indent=2)+"\n")
        for engine, row in report["engines"].items():
            print(engine, "PASS" if row["pass"] else "FAIL",row.get("error",""),
                  {k:(v["incremental_only"],v["fresh_only"]) for k,v in row.get("incremental_vs_fresh",{}).items()})
    return int(not report["pass"])


if __name__=="__main__":
    raise SystemExit(main())
