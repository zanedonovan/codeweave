#!/usr/bin/env python3
"""Replay source adjudication on the actual candidate, including public CLI reads of all six graphs."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

import adjudicated
import run_semantic_pairs
import semantic_navigation
from check_reference import PIN, SETS
from run_reference import digest
from source_truth import HERE, evaluate, reviewed_controls, require


def public_read(binary, name, files, controls):
    with tempfile.TemporaryDirectory() as work:
        root=Path(work); fixture=root/"project"; fixture.mkdir(); home=root/"home"; home.mkdir()
        hashes={}
        for path,body in files.items():
            dest=fixture/path;dest.parent.mkdir(parents=True,exist_ok=True)
            data=body.encode();dest.write_bytes(data);hashes[path]=hashlib.sha256(data).hexdigest()
        db=root/"private.db"
        env={"PATH":os.defpath,"HOME":str(home),"XDG_CONFIG_HOME":str(home),"LLVM_PROFILE_FILE":str(root/"%p.profraw")}
        def call(*args):
            return json.loads(subprocess.check_output([binary,"--db",db,"--repo","controlled",*args],
                                                      cwd=root,env=env,timeout=60))
        call("index",fixture)
        replies={}
        answers=[]
        def endpoint(n):
            return [n["filePath"],n["kind"],n["name"],n["startLine"],n["endLine"]]
        for c in controls:
            src,kind,dst=c["pair"]
            key=tuple(src)
            if key not in replies:
                res=call("callees",src[2],"--file",src[0],"--limit","64")
                require(res.get("truncated") is False and endpoint(res["root"])==src,
                        f"{name}: CLI root or result boundaries changed")
                ids={n["id"]:n for n in res["nodes"]+[res["root"]]}
                pairs=[]
                for edge in res["edges"]:
                    a,b=edge["from"],edge["to"]
                    require(a["repo"]==b["repo"]=="controlled" and a["id"] in ids and b["id"] in ids,
                            f"{name}: foreign or unpublished CLI endpoint")
                    pairs.append([endpoint(ids[a["id"]]),edge["kind"],endpoint(ids[b["id"]])])
                replies[key]=pairs
            answers.append({"pair":c["pair"],"present":[src,kind,dst] in replies[key]})
        return {"case":name,"input_sha256":hashes,"answers":answers}


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for key in ("binary","upstream","measurements","out"):
        parser.add_argument("--"+key,type=Path,required=True)
    parser.add_argument("--raw-exit-file",type=Path,required=True,help="actual exit code of the separate raw inclusion check")
    opt=parser.parse_args()
    binary, original, raw, out=(p.resolve() for p in (opt.binary,opt.upstream,opt.measurements,opt.out))
    out.mkdir(parents=True,exist_ok=False)
    read=lambda p: json.loads(p.read_bytes())
    sha=digest(binary)
    manifest=read(raw/"manifest.json")
    require(manifest.get("binary_sha256")==sha and manifest.get("reference")==PIN,
            "raw evidence does not belong to this archived executable/reference")
    require(subprocess.check_output(["git","-C",original,"rev-parse","HEAD"],text=True).strip()==PIN,
            "reference changed")
    subprocess.run(["git","-C",original,"diff","--quiet","HEAD","--"],check=True)
    # Live upstream + Rust re-index; keep evidence (nonzero findings are not discarded).
    raw_rc=opt.raw_exit_file.read_text().strip()
    require(raw_rc in {"0","1"},"raw measure did not complete normally")
    # Distinguish a real raw mismatch from missing files, bad provenance, an exit
    # caused by incomplete measurement or a substituted result from another run.
    reread=subprocess.run([sys.executable,"-B",HERE/"check_reference.py",raw],check=False)
    require(str(reread.returncode)==raw_rc, "saved raw outcome differs from the original independent gate")
    cross=subprocess.run([sys.executable,"-B",HERE/"adjudicated.py",original,binary,"--out",out/"static.json"],check=False)
    controls={r["case"]:r["controls"] for r in reviewed_controls()}
    cases=[public_read(binary,name,files,controls[name]) for name,files,*_ in adjudicated.cases(original)]
    live={"reference":PIN,"binary_sha256":sha,"cases":cases}
    (out/"public-cli.json").write_text(json.dumps(live,indent=2)+"\n")
    reports={name:read(raw/name) for name in SETS}
    historical={name:read(HERE/"b9ab135"/name) for name in SETS}
    semantic=run_semantic_pairs.run(binary,original)
    (out/"additional-source-controls.json").write_text(json.dumps(semantic,indent=2)+"\n")
    navigation=semantic_navigation.run(binary,original)
    (out/"navigation-controls.json").write_text(json.dumps(navigation,indent=2)+"\n")
    result=evaluate(reports,historical,read(out/"static.json"),live,sha,semantic,navigation)
    require(result["raw_inclusion_pass"]==(raw_rc=="0"),"raw exit contradicts source-truth report")
    require(sha==digest(binary),"candidate executable changed while measuring")
    (out/"decision.json").write_text(json.dumps(result,indent=2)+"\n")
    print(f"Raw inclusion: {'PASS' if result['raw_inclusion_pass'] else 'FAIL'}.",
          f"Reviewed source omissions: {len(result['reviewed_source_omissions'])}.",
          f"Additional exact source relationships: {len(result['additional_verified_source_relationships'])}.",
          f"Additional failures: {len(result['other_failures'])}. Source adjudication: {'PASS' if result['source_truth_pass'] else 'FAIL'}.")
    for failure in result["other_failures"]: print(failure)
    return int(bool(cross.returncode) or not result["source_truth_pass"])


if __name__=="__main__":
    raise SystemExit(main())
