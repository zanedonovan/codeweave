#!/usr/bin/env python3
"""Replay five literal pinned upstream projects; compare by natural endpoints, not generated IDs."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"quality"))
from framework_matrix import PIN, read
SELECT = {
    "indexes <Route element={<X/>}> routes from a .tsx file and links them to the component":"jsx-element",
    "resolves a Kotlin import when the file name differs from the class name":"kotlin-class",
    "resolves a Kotlin top-level function import":"kotlin-function",
    "resolves cross-language: Kotlin importing a Java class":"kotlin-java",
    "disambiguates a class-name collision across packages":"kotlin-packages",
}

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("upstream",type=Path);p.add_argument("binary",type=Path);p.add_argument("out",type=Path)
    args=p.parse_args();up=args.upstream.resolve();b=args.binary.resolve()
    assert subprocess.check_output(["git","-C",up,"rev-parse","HEAD"],text=True).strip()==PIN
    fix=Path(__file__).resolve().parents[1]/"quality/original_fixtures.cjs"
    rows=json.loads(subprocess.check_output(["node",fix,up,"--framework-integration"]))
    cases=[]
    for row in rows:
        key=SELECT.get(row["test"])
        if not key: continue
        with tempfile.TemporaryDirectory() as work:
            w=Path(work);d=w/"project";d.mkdir();home=w/"home";home.mkdir()
            env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home),SPANNERCG_KERNEL="0",SPANNERCG_NO_DAEMON="1",SPANNERCG_WORKERS="1")
            for name,src in row["files"].items():
                f=d/name;f.parent.mkdir(parents=True,exist_ok=True);f.write_text(src)
            db=w/"port.sqlite"
            port=subprocess.run([b,"--db",db,"--repo","sample","index",d],env=env,capture_output=True,timeout=60)
            subprocess.run(["node",up/"dist/bin/codegraph.js","index",d,"--quiet"],env=env,capture_output=True,check=True,timeout=60)
            cross=lambda edges:{e for e in edges if e[0][0]!=e[2][0]}
            original=cross(read(d/".spannercg/spannercg.db",False)[0])
            actual=cross(read(db,True)[0]) if not port.returncode else set()
            cases.append({"case":key,"source":row["test"],"sha256Files":{k:hashlib.sha256(v.encode()).hexdigest() for k,v in row["files"].items()},"indexed":not port.returncode,"original":len(original),"matched":len(original&actual),"missing":sorted(original-actual),"portOnly":sorted(actual-original)})
    assert len(cases)==5
    output={"pinnedOriginal":PIN,"binary_sha256":hashlib.sha256(b.read_bytes()).hexdigest(),"scope":"Five raw-source upstream fixtures, exact distinct cross-file relationships by natural identifiers, start and end line on both ends plus relation. An edge is not runtime dispatch proof. Preserve unknown/missing even on a failed index.","cases":cases}
    args.out.write_text(json.dumps(output,indent=2)+"\n")
    for c in cases: print(c["case"],f'{c["matched"]}/{c["original"]}',len(c["portOnly"]),"port-only", "indexed" if c["indexed"] else "not indexed")
    fixed={c["case"]:c for c in cases}
    assert [fixed[k]["matched"] for k in ("jsx-element","kotlin-class","kotlin-function","kotlin-java")]==[2,3,2,2]
    jsx=fixed["jsx-element"]
    assert len(jsx["missing"])==1 and jsx["missing"][0][1]=="calls" and any(e[1]=="references" and e[0][2]=="AppRoutes" for e in jsx["portOnly"])
if __name__=="__main__":main()
