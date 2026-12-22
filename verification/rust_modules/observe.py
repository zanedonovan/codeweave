#!/usr/bin/env python3
"""Read-only public source fixture replay; never execute the indexed Rust project."""
import argparse,hashlib,io,json,os,sqlite3,subprocess,tarfile,tempfile
from pathlib import Path
COMMIT="f8a0bbff584dd5c055d02b44dff6852efa7d3f27"
CASE="crates/core/"
A=CASE+"src/query.rs";B=CASE+"src/graph.rs";S=CASE+"src/store.rs";T=CASE+"tests/graph_store.rs"
def run(binary,cwd,home,name):
    db=cwd.parent/(name+".sqlite"); env=dict(os.environ, HOME=str(home),XDG_CONFIG_HOME=str(home))
    cmd=[binary,"--db",db,"--repo","sample"]
    def cli(*args):
        return json.loads(subprocess.check_output([*cmd,*args],env=env,timeout=140))
    indexed=cli("index",cwd)
    response=cli("callers","walk","--file",B,"--limit","80")
    impacted=cli("affected",S,"--filter","**/tests/*.rs")
    with sqlite3.connect(f"file:{db}?mode=ro",uri=True) as c:
        sql="select s.name,t.name,e.line,e.col from edge e join node s on s.repo=e.repo and s.id=e.src join node t on t.repo=e.repo and t.id=e.dst where e.repo='sample' and e.kind=? and s.path=? and t.path=? and t.name=? order by e.line"
        sites=list(c.execute(sql,("calls",A,B,"walk")))
        imports=list(c.execute(sql,("imports",T,S,"Store")))
    def records(x):
        if isinstance(x,dict):
            yield x
            for v in x.values():yield from records(v)
        elif isinstance(x,list):
            for v in x:yield from records(v)
    visible=[n for n in records(response) if n.get("filePath")==A]
    callers=sorted({n["name"] for n in visible if n.get("kind")=="function"})
    other=sorted({(n.get("kind"),n.get("name")) for n in visible if n.get("kind")!="function"})
    return dict(binSHA256=hashlib.file_digest(binary.open('rb'),'sha256').hexdigest(),indexedFiles=indexed["files"],sites=sites,callers=callers,otherIncomingNodeKinds=other,storeImports=imports,includesGraphStore=T in impacted["affectedTests"],impactTruncated=impacted["truncated"])
if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("git",type=Path);p.add_argument("binary",type=Path);p.add_argument("out",type=Path);p.add_argument("--baseline",type=Path);a=p.parse_args()
    with tempfile.TemporaryDirectory() as w:
        root=Path(w);src=root/"src";src.mkdir();home=root/"home";home.mkdir()
        data=subprocess.check_output(["git","-C",a.git,"archive","--format=tar",COMMIT,"crates/core"])
        with tarfile.open(fileobj=io.BytesIO(data),mode="r:") as archive:
            for m in archive:
                if not m.isfile():continue
                dest=(src/m.name).resolve();assert dest.is_relative_to(src);dest.parent.mkdir(parents=True,exist_ok=True);dest.write_bytes(archive.extractfile(m).read())
        report={"inputCommit":COMMIT,"subtree":"crates/core","sourceSha256":{k:hashlib.sha256((src/k).read_bytes()).hexdigest() for k in [A,B,S,T]} ,"scope":"Pinned real files, CLI index/callers/affected, direct edge rows with source sites. No tests executed; static impact, not runtime coverage."}
        if a.baseline:report["previous"]=run(a.baseline.resolve(),src,home,"before")
        row=report["candidate"]=run(a.binary.resolve(),src,home,"after")
        assert [x[2] for x in row['sites']]==[310,355,458],row;assert row['callers']==sorted(x[0] for x in row['sites']),row;assert bool(row['storeImports']) and row['includesGraphStore'] and not row['impactTruncated'],row
        a.out.write_text(json.dumps(report,indent=2)+"\n")
        print(f"walk: {len(row['sites'])}/3 exact sites; actual callers: {row['callers']}; Store import at {row['storeImports'][0][2]}; affected includes {T}")
