"""Join phase-13 runtime receipts to the pinned original, without conflating profiles or skipped platforms."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import subprocess

from behavior_inventory import PIN

ROOT = Path(__file__).resolve().parents[2]
VER = ROOT / "verification"
LANE = "portable_bodies/run.py"
SELECT = "extended_bodies/select.cjs"
FORMS = {52,71,78,84,93,100,111,124,135,147,160,171,183,194,205,216,895,915,921,1547,1551,1556,1561,1566,1572,1618,1633,1648}
# (upstream suite -> selected describes or all), report transport fields and expected proof set.
PROFILES = {
 "swift":({"swift-objc-bridge":["Swift → ObjC selector bridging (auto-name rules)","ObjC selector → Swift base name candidates (reverse map)","Source-window attribute detection"],"swift-objc-bridge-resolver":["swiftObjcBridgeResolver integration"]},47,"binary_sha256:swift_probe_sha256","pinned_sources","harness_sha256",[LANE, SELECT, "swift_objc/run.py","swift_objc/adapter.mjs","@crates/extract/examples/swift_objc_probe.rs"]),
 "swift-raw":({"extraction":["Import Extraction Swift imports","Import Extraction C++ macro-prefixed function names (#1093 follow-up)"]},10,"probe_sha256:swift_probe_sha256","sources_sha256","runner_sha256",[LANE,SELECT,"swift_objc/extraction.py","swift_objc/extra-adapter.mjs","extraction_bodies/run_extraction.py","extraction_bodies/adapter.mjs","@crates/extract/examples/swift_objc_probe.rs"]),
 "forms":({"frameworks":[]},28,"sdk_sha256:route_probe_sha256","original_sha256","sources",[LANE,"file_views/sites.cjs","framework_route_bodies/run.py","framework_route_bodies/adapter.mjs"]),
 "routes":({"resolution":[]},14,"cli_sha256:binary_sha256","suite_sha256","sources",[LANE,"framework_route_bodies/resolution.py","framework_route_bodies/resolution-adapter.mjs","framework_route_bodies/resolution-sites.cjs","resolution_bodies/run.py","resolution_bodies/adapter.mjs"]),
 "reverse":({"extraction":["Rust cross-module recall"]},4,"binary_sha256:binary_sha256 sdk_probe_sha256:graph_probe_sha256","source_sha256","transport_sha256",[LANE,SELECT,"rust_examples/adapter.mjs","rust_examples/reverse_bodies.py","graph_bodies/adapter.mjs","extended_bodies/graph-adapter.mjs","portable_bodies/adapter.mjs"]),
 "reopen":({"db-reopen-on-replace":[]},6,"binary_sha256:binary_sha256 reader_probe_sha256:reopen_probe_sha256","source_sha256","harness_sha256",[LANE,"watch_storage/adapter.mjs","portable_bodies/adapter.mjs","watch_storage/supervise.py","reopen_bodies/sites.cjs","reopen_bodies/adapter.mjs","reopen_bodies/run.py"]),
 "explore":({"explore-blast-radius":[],"explore-corroboration-ranking":[]},6,"native_sha256:binary_sha256","suites_sha256","harness_sha256",[LANE,"explore_calls/original.py","explore_calls/adapter.mjs","scoped_navigation/sites.cjs","config_navigation/adapter.mjs"])
}

def need(v, msg):
    if not v: raise ValueError(msg)

def sha(b): return hashlib.sha256(b).hexdigest()

def select(name, up):
    groups,count,*_=PROFILES[name]
    sources={n:subprocess.check_output(["git","-C",up,"show",f"{PIN}:__tests__/{n}.test.ts"]) for n in groups}
    if name in ("routes","reopen"):
        script={"routes":"framework_route_bodies/resolution-sites.cjs","reopen":"reopen_bodies/sites.cjs"}[name]
        data=next(iter(sources.values()))
    else:
        script={"forms":"file_views/sites.cjs","explore":"scoped_navigation/sites.cjs"}.get(name,SELECT)
        payload={n+".test.ts":({"source":s.decode(),"groups":groups[n]} if script==SELECT else s.decode()) for n,s in sources.items()}
        data=json.dumps(payload).encode()
    rows=json.loads(subprocess.check_output(["node",VER/script,up],input=data))
    if name=="forms":rows=[r for r in rows if r["line"] in FORMS]
    if name=="routes":rows=[r for r in rows if r["title"].startswith("Resolution Module Integration Tests ")]
    ids={(r["file"],r["line"]):r for r in rows}
    need(len(ids)==len(rows)==count, "duplicate/missing pinned declaration: "+name)
    return ids,{k:sha(v) for k,v in sources.items()}

def join(name, d, manifest, selected, sources):
    _,_,identities,source_field,harness_field,support=PROFILES[name]
    need(d["upstream"]==PIN,"unexpected upstream")
    for pair in identities.split():
        resp,key=pair.split(":")
        h=manifest[key]; need(len(h)==64 and all(c in "0123456789abcdef" for c in h) and d.get(resp)==h,"wrong measured artifact "+key)
    paths=[ROOT/x[1:] if x.startswith("@") else VER/x for x in support]
    relative=VER if name in ("explore","reopen") else ROOT
    need(d[harness_field]=={str(p.relative_to(relative)):sha(p.read_bytes()) for p in paths}, "stale adapter/runner "+name)
    src=({k+".test.ts":v for k,v in sources.items()} if name=="swift-raw" else sources if name in ("explore","swift") else next(iter(sources.values())))
    need(d[source_field]==src,"unbound source bytes "+name)
    seen=set(); stats=Counter(); observations=[]
    for c in d["cases"]:
        key=c["file"],c["line"]
        need(key in selected and key not in seen,"unexpected or repeated declaration")
        want=selected[key]; seen.add(key)
        need((c["title"],c["expect_sites"])==(want["title"],want["expect_sites"]),"wrong exact title or assertion count")
        ref=c.get("original" if name=="swift-raw" else "reference")
        nat=c.get("native" if name in ("reopen","explore") else "rust")
        if name=="reopen":
            need(d.get("platform") in ("linux","darwin") and c.get("gate")==want["gate"],"wrong actual platform predicate")
            skip=want["gate"]=="windowsOnly"
            need(c.get("platform_skipped") is skip,"inconsistent platform status")
            if skip:
                need(ref is None and nat is None,"recorded outcome for an unexecuted platform")
                stats["platform_unexecuted"]+=1
                observations.append({**want,"reference":None,"native":None})
                continue
        need(ref and ref["status"]=="passed" and nat and nat["status"] in ("failed","passed"),"not a genuine paired outcome")
        if nat["status"]=="failed":need(nat.get("failure"),"unexplained failure")
        stats["paired"]+=1;stats["native_raw_pass"]+=nat["status"]=="passed"
        observations.append({**want,"reference":ref,"native":nat})
    need(seen==selected.keys(),"missing measured declaration")
    return dict(stats),observations

def measure(up, directory):
    m=json.loads((directory/"manifest.json").read_bytes());base=json.loads((directory/"vitest-inventory.json").read_bytes())
    need((base["binary_sha256"],base["product_commit"],base["reference"])==(m["binary_sha256"],m["product_commit"],PIN),"wrong base inventory")
    old={}; whole=set(); anypaired=set()
    for f,group in base["files"].items():
        for r in group["cases"]:
            ident=f.removeprefix("__tests__/"),r["line"]; old[ident]=r
            ev=r.get("evidence",{})
            if any(k.startswith("unchanged_") for k in ev):whole.add(ident)
            if set(ev)-{"reference_tests_run"}:anypaired.add(ident)
    need(len(old)==base["static_declaration_sites"] and len(anypaired)==base["case_site_counts"]["any_paired_observation"],"baseline census mismatch")
    initial=len(whole); initial_any=len(anypaired); extras={}; enhanced=Counter(); causes={}; allrows={}
    for name in PROFILES:
        ids,src=select(name,up);report=json.loads((directory/f"p13-{name}.json").read_bytes())
        ct,rows=join(name,report,m,ids,src);enhanced.update(ct);causes[name]=ct;allrows[name]=rows
        for r in rows:
            key=r["file"],r["line"]; prior=old.get(key)
            if prior is None:
                need(name=="reopen" and r["gate"] in ("posixOnly","windowsOnly"),"unexpected base census gap")
                extras[key]=r["gate"]
            else:need(r["title"]==prior["title"] or r["title"].endswith(" "+prior["title"]),"collision with base declaration")
            if r["native"] is not None:whole.add(key);anypaired.add(key)
    need(len(extras)==5,"changed count of source-verified platform aliases")
    return dict(reference=PIN,product_commit=m["product_commit"],binary_sha256=m["binary_sha256"],baseline_sha256=sha((directory/"vitest-inventory.json").read_bytes()),historical_census=len(old),platform_aliases_added=[{"file":k[0],"line":k[1],"form":v} for k,v in sorted(extras.items())],recognized_census=len(old)+len(extras),sites_whole_before=initial,sites_whole_after=len(whole),sites_any_before=initial_any,sites_any_after=len(anypaired),sites_no_recorded_pair=len(old)+len(extras)-len(anypaired),new_runtime_counts=dict(enhanced),per_profile=causes,scope="Source-pinned body/adapter replay. A passing spelling/inspection/mock fixture is not project/runtime parity. The prior static census did not count the five individually verified local platform aliases; one Windows-only declaration has no run. No assumptions about further unrecognized wrappers.",cases=allrows)

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("upstream",type=Path);p.add_argument("reports",type=Path);p.add_argument("--out",type=Path,required=True);a=p.parse_args()
    res=measure(a.upstream.resolve(),a.reports.resolve());a.out.write_text(json.dumps(res,ensure_ascii=False,indent=2)+"\n")
    print(json.dumps({k:v for k,v in res.items() if k not in ("cases","scope")},indent=2))
