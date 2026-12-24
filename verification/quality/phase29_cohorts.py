"""Rejoin 19 original-only/unavailable candidates and 41 older paired declarations."""
from collections import Counter
import json
from pathlib import Path
import subprocess

from phase14_cohorts import PIN, ROOT, VER, digest, load, require, sdict
from phase15_cohorts import verified_receipt
from phase17_cohorts import ident
from phase19_cohorts import outcome
from phase27_cohorts import ledger, select as prior_select
import phase28_cohorts as p28

AST="quality/phase16_sites.cjs"
NEW={
    "queue":("query-pool",[70,74,77,87,94,118,127,148,163,173,183,200],"stdio_startup/sites.cjs"),
    "registry":("daemon-registry",[59,68,72,83,97,105],AST),
    "bind":("daemon-bind-failure",[40],"daemon_control29/sites.cjs"),
}
REPEAT={
    "factory":("resolution",[3945,3967,3983,4000,4026,4043,4058,4076,4092],AST),
    "git":("git-hooks",[50,68,78,90,102,116,129],AST),
}
EXPECTED_NEW={"queue":(12,29),"registry":(6,16),"bind":(1,4)}
EXPECTED_REPEAT={"factory":(9,14,9),"git":(7,25,7),"scip":(13,50,13),"receiver":(12,49,32)}

def select(key,up):
    if key in ("scip","receiver"):
        return prior_select("p19-scip" if key=="scip" else "p25-receiver-repeat",up)
    stem,lines,selector=(NEW|REPEAT)[key];file=stem+".test.ts"
    src=subprocess.check_output(["git","-C",up,"show",f"{PIN}:__tests__/{file}"])
    doc=json.loads(subprocess.check_output(["node",VER/selector,up],input=json.dumps(
        dict(file=file,source=src.decode(),lines=lines)).encode()))
    rows={ident(r):r for r in doc}
    require(len(rows)==len(doc)==len(lines) and {r["line"]for r in doc}==set(lines),"nonliteral or incomplete source selection")
    require(all(r["file"]==file and r.get("condition")==("posix" if key=="bind" else None)
                and r.get("parameter_id") is None and r.get("parameter_origin") is None
                for r in doc),"unexpected runtime identity/condition")
    return rows,{file:digest(src)}

def prior_latest(d,m,up,*,actual_previous):
    known,whole,paired=ledger(d,m)
    # P28's only new pairs were the seven Git literal bodies and two stdio
    # process bodies; replay their actual receipts, not an old gain comparator.
    for key in ("store","mcp"):
        path=d/f"p28-{key}.json";sel,h=p28.select(key,up)
        rep=p28.typed_counts(key,verified_receipt(path,m),m,h,up)
        _,rows=p28.observe_new(key,rep,sel)
        for r in rows:
            if r["native"] is not None:
                site=r["file"],r["line"]
                require(site in known and site not in paired,"duplicate prior P28 attribution")
                whole.add(site);paired.add(site)
    require((len(known),len(whole),len(paired))==(2920,1903,1927),"wrong prior complete site domain")
    if actual_previous:
        inv=verified_receipt(d/"phase28-inventory.json",m)
        require((inv["product_commit"],inv["binary_sha256"],inv["reference"])==(m["product_commit"],m["binary_sha256"],PIN),"wrong prior ledger subject")
        require((inv["recognized_census"],inv["whole_after"],inv["any_after"])==(len(known),len(whole),len(paired)),"wrong prior ledger counts")
    return known,whole,paired

def new_rows(key,rep,sel,*,unavailable=False):
    rows=[];seen=set();ct=Counter()
    for c in rep:
        k=ident(c)
        require(k in sel and k not in seen,"unexpected reference-only case");seen.add(k)
        base=sel[k]
        require(c["expect_sites"]==base["expect_sites"] and c.get("condition")==base.get("condition")
                and c.get("parameter_id")==base.get("parameter_id") and c.get("parameter_origin")==base.get("parameter_origin"),
                "changed pinned declaration")
        require(c.get("rust") is None and bool(c.get("native_scope")),"reference-only helper falsely paired")
        ref=c.get("reference")
        if unavailable:
            require(ref is None and c.get("not_attempted"),"unavailable original falsely credited")
            ct["unavailable_original"]+=1
        else:
            require(not c.get("not_attempted") and outcome(ref)=="passed","missing actual original outcome")
            calls=ref["observed_assertion_calls" if key=="queue" else "assertion_calls"]
            require(type(calls)is int and calls>0,"original reached no matcher")
            require(key!="queue" or ref.get("asserted") is True,"contradictory assertion flag")
            ct.update(original_asserted_pass=1,reference_only=1,observed_original_assertion_calls=calls)
        rows.append(dict(**base,reference=ref,native=None,native_exclusion=c["native_scope"],
                         not_attempted=c.get("not_attempted")))
    require(seen==sel.keys(),"incomplete reference-only domain")
    return dict(ct),rows

def repeat_rows(rep,old,sel,key):
    def collect(d):
        rows={}
        for c in d["cases"]:
            k=ident(c)
            if k not in sel:continue
            base=sel[k]
            require(k not in rows and outcome(c["reference"])=="passed","repeat missing/duplicate original")
            require("expect_sites" not in c or c["expect_sites"]==base["expect_sites"],"changed assertion sites")
            for f in ("condition","parameter_id","parameter_origin"):
                require(c.get(f)==base.get(f),"changed expanded runtime identity")
            require(not c.get("not_attempted") and not c.get("platform_skipped") and not c.get("native_scope"),"unexecuted credit")
            outcome(c["rust"]);rows[k]=c
        require(rows.keys()==sel.keys(),"incomplete repeated domain")
        return rows
    a,b=map(collect,(old,rep));ct=Counter();rows=[]
    for k,s in sel.items():
        prev,now=a[k],b[k]
        before=outcome(prev["rust"])=="passed";after=outcome(now["rust"])=="passed"
        require(prev["reference"]==now["reference"],"changed original outcome")
        if key=="git":
            require(all(type(x["assertion_calls"])is int and x["assertion_calls"]>0
                        for x in (prev["reference"],prev["rust"],now["reference"],now["rust"])),
                    "literal git body reached no matcher")
        ct.update(original_asserted_pass=1,previous_raw_pass=int(before),current_raw_pass=int(after),
                  gains=int(after and not before),losses=int(before and not after))
        rows.append(dict(**s,reference=now["reference"],native=now["rust"],prior_native=prev["rust"]))
    return dict(ct),rows

def bind_repeat(key,rep,m,h,prior):
    require(rep["upstream"]==PIN,"wrong original revision")
    if key=="receiver":
        require(rep["binary_sha256"]==m["binary_sha256"] and rep["source_sha256"]==prior["source_sha256"]
                and rep["sources"]==prior["sources"] and len(rep["cases"])==32,"wrong receiver source/transport")
        require(rep["source_sha256"]==next(iter(h.values())),"wrong receiver source blob")
    elif key=="scip":
        require(rep["cli_sha256"]==m["binary_sha256"] and rep["sdk_sha256"]==m["scip_probe_sha256"]
                and rep["source_sha256"]==prior["source_sha256"]==h and rep["transport_sha256"]==prior["transport_sha256"]
                and rep["reference_worker_sha256"]==prior["reference_worker_sha256"] and len(rep["cases"])==24,
                "wrong SCIP source/binary/probe/transport")
    else:
        require(rep["binary_sha256"]==m["binary_sha256"],"wrong native binary")
        if key=="factory":
            require(rep["source_sha256"]==next(iter(h.values())) and len(rep["cases"])==70,"wrong full resolution source")
            for f in ("adapter_sha256","runner_sha256","lane_sha256","manifest_sha256","selection_sha256"):
                require(rep[f]==prior[f],"changed full resolution transport")
        elif key=="git":
            require(rep["suites"]==h and rep["sources"]==prior["sources"] and len(rep["cases"])==7,"wrong Git source/transport")

def measure(up,directory,prior):
    m=load(directory/"manifest.json");om=load(prior/"manifest.json")
    require(m["reference"]==om["reference"]==PIN,"wrong original manifest subject")
    known,whole,paired=prior_latest(directory,m,up,actual_previous=False)
    require((known,whole,paired)==prior_latest(prior,om,up,actual_previous=True),"prior membership changed")
    profiles={};seen=set();new_counts=Counter();repeat_counts=Counter()
    queue_path=directory/"p29-queue-reference.json";queue=verified_receipt(queue_path,m)
    reg_path=directory/"p29-daemon-reference.json";reg=verified_receipt(reg_path,m)
    require(queue["upstream"]==reg["upstream"]==PIN,"wrong original fixture revision")
    require(queue["package_sha256"]==digest(subprocess.check_output(["git","-C",up,"show",f"{PIN}:package.json"])),"wrong pinned original package")
    require(queue["harness_sha256"]==sdict([VER/f for f in ("read_admission29/reference.py","stdio_startup/sites.cjs",
            "task_context/assertions.mjs","portable_bodies/run.py")],VER),"wrong query pool original harness")
    require(reg["sources"]==sdict([VER/f for f in ("daemon_control29/reference.py","daemon_control29/sites.cjs",
            AST,"portable_bodies/run.py")],ROOT),"wrong daemon original harness")
    probe=reg["actual_af_unix_control"]
    unavailable=not(probe["valid_free_bind"] and probe["directory_negative_observed"])
    for key in NEW:
        sel,h=select(key,up);by={k[:2]:v["expect_sites"]for k,v in sel.items()}
        require((len(by),sum(by.values()))==EXPECTED_NEW[key],"wrong reference-only static domain")
        require(set(by)<=known and not(set(by)&(paired|seen)),"new original-only selection overlaps prior")
        seen.update(by)
        if key=="queue":
            require(queue["source_sha256"]==next(iter(h.values())),"wrong QueryPool source")
            require(queue["counts"]==dict(reference_passed=12,reference_actual=12,native_actual=0),"wrong QueryPool counts")
            report=queue_path;cases=queue["cases"]
        else:
            require(all(reg["suites"].get(f)==v for f,v in h.items()),"wrong registry source")
            require(reg["native_paired"]==0 and reg["reference_only_execution_count"]==6+int(not unavailable),
                    "wrong registry availability/attribution")
            report=reg_path;cases=[c for c in reg["cases"] if c["file"] in h]
        ct,rows=new_rows(key,cases,sel,unavailable=(key=="bind" and unavailable))
        new_counts.update(ct)
        profiles[key]=dict(source_sha256=h,report_sha256=digest(report.read_bytes()),counts=ct,cases=rows)
    names={"factory":"resolution-bodies","git":"p28-store","scip":"p19-scip","receiver":"p17-es-full"}
    for key,name in names.items():
        path=directory/(name+".json");oldpath=prior/(name+".json")
        sel,h=select(key,up);by={k[:2]:v["expect_sites"]for k,v in sel.items()}
        require((len(by),sum(by.values()),len(sel))==EXPECTED_REPEAT[key],"wrong old repeated domain")
        require(set(by)<=whole and not(set(by)&seen),"repeat not previously whole or overlaps")
        seen.update(by)
        old=verified_receipt(oldpath,om);rep=verified_receipt(path,m)
        bind_repeat(key,old,om,h,old)
        bind_repeat(key,rep,m,h,old)
        ct,rows=repeat_rows(rep,old,sel,key)
        repeat_counts.update(ct)
        profiles[key]=dict(source_sha256=h,report_sha256=digest(path.read_bytes()),
                           prior_report_sha256=digest(oldpath.read_bytes()),counts=ct,cases=rows)
    require(len(seen)==60 and sum(len(p["cases"])for p in profiles.values())==80,
            "wrong total planned source/runtime domain")
    require(new_counts["original_asserted_pass"]==18+int(not unavailable) and
            new_counts["reference_only"]==18+int(not unavailable)
            and new_counts["unavailable_original"]==int(unavailable)
            and repeat_counts["original_asserted_pass"]==61 and repeat_counts["previous_raw_pass"]==47,"wrong actual original counts")
    return dict(reference=PIN,product_commit=m["product_commit"],binary_sha256=m["binary_sha256"],
                prior_product=om["product_commit"],prior_ledger_sha256=digest((prior/"phase28-inventory.json").read_bytes()),
                recognized_census=len(known),whole_before=len(whole),whole_after=len(whole),
                any_before=len(paired),any_after=len(paired),unlinked=len(known)-len(paired),
                distinct_source_sites=60,static_expect_sites=187,planned_runtime_rows=80,
                new_distinct_source_sites=19,new_static_expect_sites=49,repeat_distinct_source_sites=41,
                repeat_static_expect_sites=138,new_runtime_counts=dict(new_counts),repeated_runtime_counts=dict(repeat_counts),
                profiles=profiles,scope="New original JavaScript API bodies are reference-only or genuinely unavailable, never paired. Existing fixed source identities, including actual Swift receiver parameter, are repeated with no new credit. Authored compiler/public/lifecycle/guard controls are distinct.")

if __name__=="__main__":
    import argparse
    p=argparse.ArgumentParser(description=__doc__)
    for a in ("upstream","snapshot","prior"):p.add_argument(a,type=Path)
    p.add_argument("--out",required=True,type=Path)
    a=p.parse_args();d=measure(a.upstream.resolve(),a.snapshot.resolve(),a.prior.resolve())
    a.out.write_text(json.dumps(d,indent=2)+"\n")
    print(d["new_runtime_counts"],d["repeated_runtime_counts"])
