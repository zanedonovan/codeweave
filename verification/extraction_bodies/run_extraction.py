#!/usr/bin/env python3
"""Replay unchanged source-local Vitest bodies against original TS and native Rust extraction APIs."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent/"portable_bodies"))
from run import PIN, digest, lane, pinned_tests

GROUPS={
  "extraction":("Language Detection","Nix Extraction","TypeScript Extraction","Arrow Function Export Extraction",
     "Type Alias Extraction","Exported Variable Extraction","File Node Extraction","Python Extraction",
     "Go Extraction","Rust Extraction","Java Extraction","C# Extraction","PHP Extraction","Swift Extraction",
     "Kotlin Extraction","Dart Extraction"),
  "mybatis-extractor-robustness":("MyBatis extractor — attribute quoting","MyBatis extractor — XML comments",
     "MyBatis extractor — duplicate-id collision (#1182 gap 4)","iBatis 2 <sqlMap> coverage (#1182 gap 3)"),
}
ALIASES=("../src/extraction/languages/c-cpp","../src/extraction/tree-sitter","../src/extraction/grammars",
         "../src/extraction","../src/utils","../src")


def select(upstream, pinned):
    inputs={f+".test.ts":{"source":source.decode(),"groups":GROUPS[f]} for f,source in pinned.items()}
    manifest=json.loads(subprocess.check_output(["node",HERE/"sites.cjs",upstream],
                                                 input=json.dumps(inputs).encode(),timeout=30))
    expected={(i["file"],i["title"]):i for i in manifest}
    if len(expected)!=len(manifest):raise ValueError("ambiguous test title")
    return expected


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--upstream",type=Path,required=True);p.add_argument("--probe",type=Path,required=True)
    p.add_argument("--out",type=Path,required=True);p.add_argument("--strict",action="store_true")
    args=p.parse_args();up=args.upstream.resolve()
    pinned=pinned_tests(up,PIN,tuple(GROUPS));selected=select(up,pinned)
    # Anchor names and complete groups so no substring captures an unwanted suite.
    pattern="^(?:"+"|".join(re.escape(g) for groups in GROUPS.values() for g in groups)+") "
    opts=dict(require_assertions=True,pattern=pattern,expected_count=len(selected),adapter_path=HERE/"adapter.mjs",alias_names=ALIASES)
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);probe=base/"probe";shutil.copy2(args.probe,probe)
        reference=lane(base,up,probe,False,pinned,**opts);native=lane(base,up,probe,True,pinned,**opts)
        if pinned_tests(up,PIN,tuple(GROUPS))!=pinned:raise ValueError("upstream inputs changed during replay")
        if set(reference)!=set(selected) or set(native)!=set(selected):raise ValueError("runtime and AST case lists differ")
        counts=lambda rows:sum(c["status"]=="passed" for c in rows.values())
        report={"upstream":PIN,"scope":"Unchanged original source-local Vitest bodies against two extraction APIs. The port calls cg_extract::detect_language/extract_raw via a verification executable, not the Codeweave CLI, store, or resolver. expect_sites are static per-body locations, not executed assertions.",
                "probe_sha256":digest(probe),"adapter_sha256":digest(HERE/"adapter.mjs"),
                "probe_source_sha256":digest(HERE.parents[1]/"crates/extract/examples/portable_body_probe.rs"),
                "test_sha256":{n:hashlib.sha256(v).hexdigest() for n,v in pinned.items()},"describes":GROUPS,
                "reference_passed":counts(reference),"native_passed":counts(native),"total":len(selected),
                "cases":[{**selected[k],"reference":reference[k],"rust":native[k]} for k in sorted(selected)]}
        args.out.write_text(json.dumps(report,indent=2,ensure_ascii=False)+"\n")
        print(f"Reference {counts(reference)}/{len(selected)}; native {counts(native)}/{len(selected)}")
        for k,r in native.items():
            if r["status"]!="passed":print(k[1],r.get("failure",""))
        if counts(reference)!=len(selected):raise SystemExit("original suite not green")
        if args.strict and counts(native)!=len(selected):raise SystemExit("native body differences")


if __name__=="__main__":main()
