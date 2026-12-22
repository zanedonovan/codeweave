"""One ambiguous edition, one specific Vitest assertion; never a general Scala exemption."""
from pathlib import Path
from whole_body import HERE,PIN,canonical,digest,need,read,sha

LINE=4157
TITLE="Resolution Module Scala chained static-factory call resolution (#645/#608 mechanism) resolves a case-class apply construction Point(x).dist() on the constructed class"
SUITE="ed1ba17aa8a0cf147176d820688ee300528272cd55a160c23a030c818884ec99"
SRC="05da00d68bbdc1bc99f6e9f0e331ddf8832d0e6059fc116a81c4953f3cf26a1e"
CASE="df3d917f2cf054ee00549b9d3452f8fc5e4a8984c500af3735ba918d16f0a532"
JARS="5602f0a18471665d95b26f9cea61298fadba12c1f3dec09655a3073e020a0f81"
COMPILER_EXPECTED_SHA="3b352949fe513ab01ab77260ddcc6e1b1a0038aff167fa2977cfecea9d3a50c6"
TOOL=HERE.parent/"scala_php_factory"
OWNER=["Main.scala","method","run",8,"Main::run"]
TARGETS=[["Main.scala","method","dist",2,"Point::dist"],["Main.scala","method","dist",5,"Other::dist"]]
S3='scalaVersion := "3.3.8"\n'
S2='scalaVersion := "2.13.16"\n'
# Return to the *positive* before each veto: removing a setting must really invalidate a warm positive.
SCENARIOS=(
    ("unversioned",None,SRC,False),("scala3",S3,SRC,True),("scala2",S2,SRC,False),
    ("before-ambiguity",S3,SRC,True),("ambiguous",S3+S2,SRC,False),
    ("before-removal",S3,SRC,True),("removed",None,SRC,False),("case-class-scala2",S2,CASE,True),
)

def apply(raw,p):
    need(p["upstream"]==PIN and p["cli_sha256"]==raw["provenance"]["cli_sha256"] and p["suite_sha256"]==SUITE, "Scala proof not bound to this run")
    old=TOOL/"compiler-observed.json";need(digest(old)==COMPILER_EXPECTED_SHA and digest(TOOL/"compiler-jars.json")==JARS,"unexpected Scala compiler evidence contract")
    actual=[f for f in raw["raw_failures"] if f["profile"]=="resolution-bodies" and f["line"]==LINE]
    ok=(len(actual)==1 and actual[0]["file"]=="resolution.test.ts" and actual[0]["title"]==TITLE and actual[0]["outcome"]=={
        "status":"failed","failure":"AssertionError: expected [] to deeply equal [ 'run' ]","failure_count":1,"phase":"body_assertion_failed",
        "first_source_frame":{"file":"resolution.test.ts","line":4172,"column":50}})
    errors=[]
    if not ok:errors.append("exact original #4157 assertion did not fail as measured")
    if p["compiler"]!=read(old):errors.append("the two verified compilers did not reproduce all four discriminating outcomes")
    if p["corrected_bodies"]!={"scala3":{"status":"passed"},"case-class-scala2":{"status":"passed"}}:errors.append("unchanged assertions must pass on both repaired projects")
    rows=p["warm"]
    need([r["scenario"] for r in rows]==[x[0] for x in SCENARIOS],"Scala scenarios missing, reordered or substituted")
    for r,(name,setting,body,positive) in zip(rows,SCENARIOS,strict=True):
        expected=[dict(owner=OWNER,target=t,graph=positive and i==0,callers=positive and i==0,callees=positive and i==0) for i,t in enumerate(TARGETS)]
        proof=[{"basis":"scala-local-declared-factory-result","scalaVersion":"3.3.8" if body==SRC else None,
                "sourceSetting":"build.sbt:scalaVersion" if body==SRC else None}] if positive else []
        if not (r["source_sha256"]==body and r["setting_sha256"]==(sha(setting.encode()) if setting else None) and
                r["stored_basis"]==proof and r["links"]==expected):
            errors.append(name+": incorrect input, stored provenance, decoy or public navigation")
    # These are independently required *in addition* to the three C#/Go controls.
    quals=list(raw["semantic_qualifications"]);remaining=list(raw["remaining"]);problems=list(raw["control_failures"])
    if errors:problems.append({"line":LINE,"reason":"; ".join(errors)})
    else:
        need(actual[0] in remaining,"Scala body was already excused by another policy")
        remaining.remove(actual[0]);quals.append({"line":LINE,"assertion":4172,"file":"resolution.test.ts","reason":"unversioned Scala 2/3 discrepancy; real compiler and public edition controls"})
    return dict(raw,remaining=remaining,semantic_qualifications=quals,control_failures=problems,release_gate_pass=not problems and not remaining)
