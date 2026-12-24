"""Rebind older P27/P28 fixed cohorts to a new actual receiver comparison.

The immutable old exact-gain wrappers and their actual exit receipts are not
changed. This verifier recognizes the explicit P29 comparison of the same
32 source/runtime rows to the sealed .71 result.
"""
import json
from collections import Counter
from pathlib import Path

from phase14_cohorts import PIN, VER, digest, load, require
from phase15_cohorts import verified_receipt
from phase19_cohorts import outcome
import phase27_cohorts as p27
import phase28_cohorts as p28

def current_receiver(directory,prior69,prior70,prior71):
    paths=[d/"p25-receiver-repeat.json" for d in (prior69,prior70,prior71,directory)]
    manifests=[load(p.parent/"manifest.json")for p in paths]
    reports=[verified_receipt(p,m)for p,m in zip(paths,manifests)]
    require(all(r["binary_sha256"]==m["binary_sha256"] and r["upstream"]==m["reference"]==PIN
                for r,m in zip(reports,manifests)),"wrong receiver intermediate manifest subject")
    drivers=("constructed25/replay.py","local_receivers27/replay.py",
             "luau_receiver28/replay.py","swift_local29/replay.py")
    require(all(r["driver_sha256"]==digest((VER/f).read_bytes())for r,f in zip(reports,drivers)),
            "wrong exact comparator chain")
    require(all(reports[i]["prior_receipt_sha256"]==digest(paths[i-1].read_bytes())for i in range(1,len(paths))),
            "wrong prior comparison receipt")
    require(all(r["sources"]==reports[0]["sources"] and r["source_sha256"]==reports[0]["source_sha256"]
                and r["upstream"]==PIN and len(r["cases"])==32 for r in reports),
            "changed original runtime transport")
    raw=directory/"p17-es-full.json";actual=verified_receipt(raw,load(directory/"manifest.json"))
    cur=reports[-1]
    require(cur["current_raw_receipt_sha256"]==digest(raw.read_bytes()) and cur["cases"]==actual["cases"]
            and cur["binary_sha256"]==actual["binary_sha256"] and cur["sources"]==actual["sources"]
            and cur["source_sha256"]==actual["source_sha256"],"comparison is not exact actual raw bytes")
    return dict(driver_sha256=cur["driver_sha256"],actual_raw_receipt_sha256=digest(raw.read_bytes()),
                comparator_receipt_sha256=digest(paths[-1].read_bytes()),
                preceding_actual_receipts_sha256=[digest(p.read_bytes())for p in paths[:-1]])

def measure27(up,directory,prior69,prior70,prior71):
    m=load(directory/"manifest.json");om=load(prior69/"manifest.json")
    require(m["reference"]==om["reference"]==PIN,"wrong original")
    transition=current_receiver(directory,prior69,prior70,prior71)
    known,whole,paired=p27.ledger(directory,m)
    require((known,whole,paired)==p27.ledger(prior69,om),"prior fixed site domain changed")
    profiles={};selected={};mdsel={};mdhashes={};sites=set();counts=Counter()
    for profile in p27.SITES:
        sel,h=p27.select(profile,up)
        oldpath=prior69/(profile+".json");path=directory/(profile+".json")
        old=p27.bind(profile,verified_receipt(oldpath,om),om,h)
        new=p27.bind(profile,verified_receipt(path,m),m,h)
        for field in ("source_sha256","suite_sha256","original_test_sha256","inputs_sha256",
                      "harness_sha256","sources","transport_sha256","reference_worker_sha256"):
            require(old.get(field)==new.get(field),"changed original source/transport")
        if profile!="p25-receiver-repeat":
            require(old.get("driver_sha256")==new.get("driver_sha256"),"changed historical driver")
        a=p27.observe(old,sel);b=p27.observe(new,sel)
        domain={k[:2]for k in sel}
        require(domain<=known and domain<=whole and not domain&sites,"new or duplicate old site")
        sites.update(domain);selected.update(sel)
        if profile in ("scoped-file","p24-mcp"):mdsel.update(sel);mdhashes.update(h)
        rows=[];ct=Counter()
        for k,s in sel.items():
            ref=b[k]["reference"];nat=b[k]["rust"];previous=a[k]["rust"]
            before=outcome(previous)=="passed";after=outcome(nat)=="passed"
            ct.update(original_asserted_pass=1,previous_raw_pass=int(before),current_raw_pass=int(after),
                      gains=int(after and not before),losses=int(before and not after))
            rows.append(dict(**s,reference=ref,native=nat,prior_native=previous))
        counts.update(ct)
        profiles[profile]=dict(source_sha256=h,prior_sha256=digest(oldpath.read_bytes()),
                               report_sha256=digest(path.read_bytes()),counts=dict(ct),cases=rows)
    require(len(sites)==60 and len(selected)==80 and sum(p27.STATIC.values())==184,"wrong old fixed domain")
    require(counts["previous_raw_pass"]==46 and counts["original_asserted_pass"]==80,"wrong old fixed baseline")
    return dict(reference=PIN,product_commit=m["product_commit"],binary_sha256=m["binary_sha256"],
                prior_product_commit=om["product_commit"],prior_binary_sha256=om["binary_sha256"],
                prior_manifest_sha256=digest((prior69/"manifest.json").read_bytes()),
                ledger_sha256=digest((directory/"phase26-inventory.json").read_bytes()),
                distinct_source_sites=60,static_expect_sites=184,runtime_rows=80,new_declaration_sites=0,
                counts=dict(counts),explicit_markdown=p27.markdown(directory,m,mdsel,mdhashes),
                comparator_transition=transition,profiles=profiles)

def measure28(up,directory,prior69,prior70,prior71):
    m=load(directory/"manifest.json");om=load(prior70/"manifest.json")
    transition=current_receiver(directory,prior69,prior70,prior71)
    known,whole,paired=p27.ledger(directory,m);old_known,old_whole,old_paired=p27.ledger(prior70,om)
    require((known,whole,paired)==(old_known,old_whole,old_paired),"earlier attribution changed")
    before=len(whole),len(paired);profiles={};seen=set();new_counts=Counter();repeated_counts=Counter()
    for key in ("store","mcp"):
        path=directory/f"p28-{key}.json";sel,h=p28.select(key,up)
        rep=p28.typed_counts(key,verified_receipt(path,m),m,h,up)
        ct,rows=p28.observe_new(key,rep,sel)
        domain={k[:2]for k in sel}
        require(domain<=known and not domain&seen and not domain&old_paired and domain<=p28.NEW,
                "wrong historical newly linked domain")
        seen.update(domain)
        for r in rows:
            if r["native"] is not None:
                k=r["file"],r["line"];whole.add(k);paired.add(k)
        new_counts.update(ct)
        profiles[key]=dict(source_sha256=h,report_sha256=digest(path.read_bytes()),counts=ct,cases=rows)
    for key,name,oldname in (("index","p28-kmp-repeat","p26-index"),
                              ("receiver","p25-receiver-repeat","p25-receiver-repeat"),
                              ("rn","p28-rn-repeat",None)):
        path=directory/(name+".json");rep=verified_receipt(path,m);sel,h=p28.select(key,up)
        if key=="rn":
            require(rep["upstream"]==PIN and rep["cli_sha256"]==m["binary_sha256"]
                    and rep["prior_cli_sha256"]==om["binary_sha256"]
                    and rep["source_sha256"]==h["react-native-bridge.test.ts"]
                    and rep["new_declaration_sites"]==0,"wrong RN repeat subject")
            require(rep["driver_sha256"]==digest((VER/"kotlin_rn28/replay.py").read_bytes()),"wrong RN comparator")
            old=[];actual=[]
            for raw,helper in (("p20-mobile","mobile_probe_sha256"),("p22-framework","route_probe_sha256")):
                a=prior70/(raw+".json");b=directory/(raw+".json")
                x=verified_receipt(a,om);y=verified_receipt(b,m)
                require(rep["reports"][raw]==dict(prior_sha256=digest(a.read_bytes()),
                        current_sha256=digest(b.read_bytes()),sdk_sha256=y["sdk_sha256"],
                        prior_sdk_sha256=x["sdk_sha256"]),"wrong exact RN raw receipt")
                require(y["cli_sha256"]==m["binary_sha256"] and y["sdk_sha256"]==m[helper]
                        and x["cli_sha256"]==om["binary_sha256"] and x["sdk_sha256"]==om[helper]
                        and x["transport_sha256"]==y["transport_sha256"],"wrong actual RN executable/harness")
                require(x["source_sha256"]==y["source_sha256"]
                        and y["source_sha256"]["react-native-bridge.test.ts"]==h["react-native-bridge.test.ts"],
                        "wrong RN source")
                old.extend(c for c in x["cases"] if c["file"]=="react-native-bridge.test.ts")
                actual.extend(c for c in y["cases"] if c["file"]=="react-native-bridge.test.ts")
            require([{k:v for k,v in c.items() if k not in ("prior_rust","historical_profile")}
                     for c in rep["cases"]]==actual,"RN raw statuses modified")
            previous={"cases":old}
        else:
            a=prior70/(oldname+".json");previous=verified_receipt(a,om)
            require(rep["upstream"]==PIN and rep["new_declaration_sites"]==0,"wrong repeat subject")
            if key=="index":
                require(rep["probe_sha256"]=={"cli":m["binary_sha256"],"source":m["extraction_probe_sha256"],
                        "graph":m["graph_probe_sha256"]},"wrong KMP repeat transport")
                require(rep["source_sha256"]==h["extraction.test.ts"]
                        and rep["accepted_previous_receipt_sha256"]==digest(a.read_bytes()),"wrong KMP previous source")
                require(rep["comparison_driver_sha256"]==digest((VER/"kmp_typealias28/replay.py").read_bytes())
                        and rep["historical_body_driver_sha256"]==digest((VER/"providers26/replay.py").read_bytes()),
                        "wrong KMP wrapper")
                require(rep["harness_sha256"]==previous["harness_sha256"],"changed KMP source transport")
            else:
                require(rep["binary_sha256"]==m["binary_sha256"] and rep["source_sha256"]==previous["source_sha256"]
                        and rep["sources"]==previous["sources"],"wrong receiver source/binary")
                require(rep["driver_sha256"]==transition["driver_sha256"],"wrong current receiver comparator")
        ct,rows=p28.observe_repeat(rep,previous,sel)
        domain={k[:2]for k in sel}
        require(domain<=old_whole and domain<=known and not domain&seen,"repeat not previously paired")
        seen.update(domain);repeated_counts.update(ct)
        profiles[key]=dict(source_sha256=h,report_sha256=digest(path.read_bytes()),counts=ct,cases=rows)
    static=sum(sum({(r["file"],r["line"]):r["expect_sites"]for r in p["cases"]}.values())
               for p in profiles.values())
    require(len(seen)==65 and len(seen&p28.NEW)==20 and len(seen-p28.NEW)==45 and static==155,
            "wrong historical P28 source domain")
    require(sum(len(p["cases"])for p in profiles.values())==85,"wrong historical runtime domain")
    require(new_counts["original_asserted_pass"]==20 and new_counts["paired"]==9
            and new_counts["reference_only"]==11 and repeated_counts["original_asserted_pass"]==65
            and repeated_counts["previous_raw_pass"]==48,"wrong historical attribution")
    return dict(reference=PIN,product_commit=m["product_commit"],binary_sha256=m["binary_sha256"],
                prior_ledger_sha256=digest((directory/"phase26-inventory.json").read_bytes()),
                recognized_census=len(known),whole_before=before[0],whole_after=len(whole),
                any_before=before[1],any_after=len(paired),unlinked=len(known)-len(paired),
                distinct_source_sites=len(seen),static_expect_sites=static,planned_runtime_rows=85,
                new_distinct_source_sites=20,new_static_expect_sites=44,repeat_distinct_source_sites=45,
                repeat_static_expect_sites=111,new_runtime_counts=dict(new_counts),
                repeated_runtime_counts=dict(repeated_counts),profiles=profiles,comparator_transition=transition,
                scope="Historical P28 attribution and exact original rows, with explicit P29 receiver comparator transition. No new credit for previously paired sites or authored control outcomes.")

if __name__=="__main__":
    import argparse
    p=argparse.ArgumentParser(description=__doc__)
    for a in ("upstream","snapshot","prior69","prior70","prior71"):p.add_argument(a,type=Path)
    p.add_argument("--out27",required=True,type=Path);p.add_argument("--out28",required=True,type=Path)
    a=p.parse_args();args=[getattr(a,n).resolve()for n in ("upstream","snapshot","prior69","prior70","prior71")]
    for measure,out in ((measure27,a.out27),(measure28,a.out28)):
        d=measure(*args);out.write_text(json.dumps(d,indent=2)+"\n")
        print(d.get("counts",d.get("repeated_runtime_counts")))
