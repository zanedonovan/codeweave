#!/usr/bin/env python3
"""Project an actual frozen 70-body resolution receipt; never treat six as additional cases."""
import argparse,hashlib,json
from pathlib import Path
RES=Path(__file__).resolve().parents[1]/"resolution_bodies"
GROUPS=("Scala chained static-factory call resolution (#645/#608 mechanism)","PHP chained static-factory call resolution (#608)")
def sha(b):return hashlib.sha256(b).hexdigest()
def project(path):
    data=json.loads(path.read_text()); manifest=json.loads((RES/"body_manifest.json").read_text())
    if data["upstream"]!="0be8aa41994daa80a3f2262bed4c6ff12dc4494b" or data["total"]!=70 or data["reference_passed"]!=70:raise ValueError("not a complete passing original lane")
    declared=[(c["line"],c["title"],c["group"]) for c in manifest["cases"]]
    if [(c["line"],c["title"],c["group"]) for c in data["cases"]]!=declared:raise ValueError("mismatched declaration set")
    cases=[c for c in data["cases"] if c["group"] in GROUPS]
    if [c["line"] for c in cases]!=[3581,3595,4135,4157,4176,4199]:raise ValueError("wrong complete group")
    return {**{k:data[k] for k in ("upstream","binary_sha256","runner_sha256","adapter_sha256","lane_sha256","manifest_sha256","selection_sha256","source_sha256")},"parent_receipt_sha256":sha(path.read_bytes()),
      "cases":cases,"scope":"Six / seventy, original unchanged. Literal line 4157 remains unresolved without source dialect. See independent compiler witness.","total":6,"reference_passed":sum(c["reference"]["status"]=="passed" for c in cases),"native_passed":sum(c["rust"]["status"]=="passed" for c in cases)}
if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("completed_resolution_receipt",type=Path);p.add_argument("out",type=Path);a=p.parse_args()
    a.out.write_text(json.dumps(project(a.completed_resolution_receipt),indent=2)+"\n")
