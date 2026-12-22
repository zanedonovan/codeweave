#!/usr/bin/env python3
"""Replay two distinct predeclared sets of unchanged test bodies, with bounded native transports."""
import argparse,hashlib,json,re,shutil,subprocess,sys,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
PURE=HERE.parent/"extraction_bodies"; GRAPH=HERE.parent/"portable_bodies"
sys.path.insert(0,str(GRAPH))
from run import PIN,digest,lane,pinned_tests
PASCAL=("Unit extraction","Uses clause (imports)","Class extraction","Record extraction","Interface extraction",
        "Method extraction","Enum extraction","Property extraction","Constant extraction","Type alias extraction",
        "Call extraction","Containment edges","Full fixture: UAuth.pas","Full fixture: UTypes.pas")
ERLANG=("Function extraction","Record and type extraction","Import extraction","Call extraction",
        "escript and app resource files","Macro linkage","Behaviour extraction")
GROUPS={
 "extract":{"extraction":("Vue Extraction","Astro Extraction","DFM/FMX Extraction","COBOL Extraction",
            "VB.NET Extraction","VB.NET Extraction — scanner-backed constructs","Instantiates + Decorates edge extraction",
            *("Pascal / Delphi Extraction "+g for g in PASCAL),*("Erlang Extraction "+g for g in ERLANG))},
 "graph":{"graph":("Graph Queries getCallers() and getCallees()","Graph Queries getImpactRadius()")},
}
SUPPORT={"extract":{"source-core.mjs":PURE/"adapter.mjs"},"graph":{"cli-core.mjs":GRAPH/"adapter.mjs"}}
ALIASES={"extract":("../src/extraction/languages/c-cpp","../src/extraction/tree-sitter","../src/extraction/grammars","../src/extraction","../src/utils","../src"),
         "graph":("../src/graph/traversal","../src/index")}
def select(upstream,pinned,profile):
    data={n+".test.ts":{"source":raw.decode(),"groups":GROUPS[profile][n]} for n,raw in pinned.items()}
    manifest=json.loads(subprocess.check_output(["node",HERE/"select.cjs",upstream],input=json.dumps(data).encode(),timeout=30))
    s={(b["file"],b["title"]):b for b in manifest}
    if len(s)!=len(manifest):raise ValueError("ambiguous static title")
    return s
def measure(up,exe,profile):
    groups=GROUPS[profile];pinned=pinned_tests(up,PIN,tuple(groups));selected=select(up,pinned,profile)
    pat="^(?:"+"|".join(re.escape(g) for gs in groups.values() for g in gs)+") "
    opts=dict(pattern=pat,expected_count=len(selected),adapter_path=HERE/(profile+"-adapter.mjs"),alias_names=ALIASES[profile],
              require_assertions=True,support_modules=SUPPORT[profile])
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);f=base/"subject";shutil.copy2(exe,f)
        expected=lane(base,up,f,False,pinned,**opts);actual=lane(base,up,f,True,pinned,**opts)
        if pinned_tests(up,PIN,tuple(groups))!=pinned or expected.keys()!=selected.keys() or actual.keys()!=selected.keys():
            raise ValueError("inputs changed, case skipped or wrong body substituted")
        count=lambda r:sum(i["status"]=="passed" for i in r.values())
        return {"upstream":PIN,"scope":("Library cg_extract::extract_raw/detect_language, not stored graph." if profile=="extract" else "Native CLI index/callers/callees/impact; declaration identity from read-only persisted SQLite rows."),
                "profile":profile,"binary_sha256":digest(f),"describes":groups,
                "inputs_sha256":{n:hashlib.sha256(v).hexdigest() for n,v in pinned.items()},
                "adapters_sha256":{p.name:digest(p) for p in (opts["adapter_path"],*SUPPORT[profile].values())},
                "reference_passed":count(expected),"native_passed":count(actual),"total":len(selected),
                "cases":[{**selected[k],"reference":expected[k],"rust":actual[k]} for k in sorted(selected)]}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--upstream",type=Path,required=True)
    p.add_argument("--binary",type=Path,required=True);p.add_argument("--profile",choices=GROUPS,required=True)
    p.add_argument("--out",type=Path,required=True);p.add_argument("--strict",action="store_true");a=p.parse_args()
    x=measure(a.upstream.resolve(),a.binary.resolve(),a.profile);a.out.write_text(json.dumps(x,indent=2,ensure_ascii=False)+"\n")
    print(x["profile"],x["total"],"reference",x["reference_passed"],"native",x["native_passed"])
    for c in x["cases"]:
        if c["reference"]["status"]!="passed" or c["rust"]["status"]!="passed":print(c["title"],c["reference"],c["rust"])
    if x["reference_passed"]!=x["total"]:sys.exit("reference assertions failed")
    if a.strict and x["native_passed"]!=x["total"]:sys.exit("native assertions differ")
if __name__=="__main__":main()
