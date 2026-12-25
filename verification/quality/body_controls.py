"""Finite individual assertions only: the unchanged Vitest failure must be attributed to this source line."""
import json,re,subprocess
from pathlib import Path
from whole_body import HERE,PIN,canonical,digest,need,read,sha
POLICY=HERE/"body-gate/individual.json"
POLICY_SHA="cdd1b0a66aea0aec07721cf300c4a81403673ed71595f4b15de3da3340a445b0"
def plans():
    need(digest(POLICY)==POLICY_SHA,"unreviewed compiler-control policy")
    return read(POLICY)["cases"]

def body_sources(up,p):
    original=subprocess.check_output(["git","-C",up,"cat-file","blob",PIN+":__tests__/resolution.test.ts"]).decode()
    lines=original.splitlines()
    need(sha(original.encode())==p["suite_sha256"] and p["test"] in lines[p["line"]-1] and lines[p["failure_line"]-1].strip()==p["assertion"],"upstream assertion/source changed")
    section="\n".join(lines[p["line"]-1:p["failure_line"]]);hit=re.findall(r"path\.join\(tempDir, '"+re.escape(p["file"])+r"'\),\s*`([^`]+)`",section)
    need(len(hit)==1 and sha(hit[0].encode())==p["variants"][0]["source_sha256"],"fixture not unique")
    result=[]
    for v in p["variants"]:
        src=hit[0]
        for old,new in v["edits"]:
            need(src.count(old)==1,"source edit not unique");src=src.replace(old,new)
        need(sha(src.encode())==v["source_sha256"],"modified source not authorized")
        result.append((v,src))
    return original,result


def compile_ok(p,v,c):
    diagnostics=c["diagnostics"]
    if v["compiler"]=="valid":return c["exit"]==0 and not diagnostics and c["kind"] in (("go",) if p["file"]=="main.go" else ("roslyn","mono"))
    if not diagnostics:return False
    if p["file"]=="main.go":
        # Actual go tool compile returned 1 under Go 1.23.12 and 2 under
        # hosted Go 1.26.11 for this same exact invalid-source diagnostic.
        # Preserve its real status and reject every other exit/diagnostic.
        return type(c["exit"]) is int and c["exit"] in (1,2) and c["kind"]=="go" and len(diagnostics)==1 and bool(re.fullmatch(
            r"main\.go:6:17: multiple-value With\(Config\{\}\) \(value of type \(\*Foo, error\)\) in single-value context",diagnostics[0]))
    if c["exit"]!=1:return False
    expected=v["compiler"].split(":",1)[1]
    member={"Foo.Create":"Foo.Create()","Foo.Make":"Foo.Make(Config)","Foo.Bar":"Foo.Bar()","Foo.Build":"Foo.Build()"}[expected]
    column={"Foo.Create":22,"Foo.Make":22,"Foo.Bar":31,"Foo.Build":41}[expected]
    # Roslyn prints a second copy in its summary. The diagnostic must identify
    # precisely this symbol/accessibility violation, not just any unsuccessful compile.
    return c["kind"] in ("roslyn","mono") and all("CS0122:" in line and member in line and
        "inaccessible" in line and f"Main.cs(7,{column})" in line for line in diagnostics)

def apply(raw,proof):
    plans_=plans();need(proof["upstream"]==PIN and proof["cli_sha256"]==raw["provenance"]["cli_sha256"] and proof["policy_sha256"]==POLICY_SHA,"individual artifact not bound")
    need([p["line"] for p in plans_]==[r["line"] for r in proof["cases"]],"incomplete known source controls")
    ok=[];problems=[]
    for p,r in zip(plans_,proof["cases"],strict=True):
        failures=[f for f in raw["raw_failures"] if f["profile"]=="resolution-bodies" and f["line"]==p["line"]]
        need([v["name"] for v in p["variants"]]==[v["name"] for v in r["variants"]],"missing positive/negative fixture")
        need(len({(v["compiler"]["kind"],v["compiler"]["version"]) for v in r["variants"]})==1,"mixed compiler identities within one fixture")
        valid=len(failures)==1 and failures[0]["title"]==p["title"]
        if valid:
            outcome=failures[0]["outcome"];frame=outcome.get("first_source_frame",{})
            valid=(outcome["phase"]=="body_assertion_failed" and outcome.get("failure_count")==1 and outcome["failure"]==p["expected_failure"] and
                   frame=={"file":"resolution.test.ts","line":p["failure_line"],"column":p["column"]})
        if not valid:problems.append({"line":p["line"],"reason":"the exact invalid-source assertion did not fail as measured; refusal, unrelated error, raw false-positive or unobserved assertion cannot qualify"})
        for v,a in zip(p["variants"],r["variants"],strict=True):
            need(v["source_sha256"]==a["source_sha256"] and a["compiler"]["version"],"unbound compiler or fixture")
            expected=[{"owner":p["source"],"target":t,"graph":v["call"] and i==0,"callees":v["call"] and i==0,"callers":v["call"] and i==0} for i,t in enumerate(p["targets"])]
            if not (compile_ok(p,v,a["compiler"]) and canonical(a["links"])==canonical(expected)):
                valid=False;problems.append({"line":p["line"],"variant":v["name"],"reason":"required compiler result or an exact public/graph call relationship is absent or contrary"})
        if r["corrected_body"]!={"status":"passed"}:
            valid=False;problems.append({"line":p["line"],"reason":"the corrected original body did not actually pass all unchanged assertions"})
        if valid:ok.append({"line":p["line"],"assertion":p["failure_line"],"file":"resolution.test.ts","reason":p["reason"]})
    qualified={k["line"] for k in ok}
    remaining=[f for f in raw["raw_failures"] if not (f["profile"]=="resolution-bodies" and f["line"] in qualified)]
    return dict(raw,release_gate_pass=not remaining and not problems,remaining=remaining,semantic_qualifications=ok,control_failures=problems)
