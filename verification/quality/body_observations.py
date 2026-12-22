"""Join optional native body receipts to a census without crediting unrelated bodies."""
from collections import Counter
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess

HERE=Path(__file__).parent.resolve()
VERIFY=HERE.parent
EXT=VERIFY/"extended_bodies"
RES=VERIFY/"resolution_bodies"
def require(ok,why):
    if not ok: raise ValueError(why)
def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()
def verify_contract_digests(report,files):
    require(all(report.get(field)==digest(path) for path,field in files.items()),"unbound resolution-suite runner, invocation or body manifest")
def module(name,src):
    spec=importlib.util.spec_from_file_location(name,src)
    value=importlib.util.module_from_spec(spec);spec.loader.exec_module(value)
    return value


def bind(files,r,expected,marker):
    """Match all identities and retain native refusals as failures, not successes."""
    seen=set();counts=Counter()
    for c in r["cases"]:
        key=(c["file"],c["title"])
        require(key in expected and key not in seen, "substituted or duplicate original body")
        x=expected[key]
        require(c["line"]==x["line"] and c.get("expect_sites")==x.get("expect_sites"),"mismatched declaration or assertion sites")
        matches=[s for s in files["__tests__/"+c["file"]]["cases"]
                 if s["line"]==c["line"] and c["title"].endswith(" "+s["title"])]
        require(len(matches)==1,"missing or ambiguous location in original test census")
        first,second=c["reference"]["status"],c["rust"]["status"]
        require(first=="passed" and second in ("passed","failed"),"not a completed original/port comparison")
        marks=matches[0].setdefault("evidence",{})
        require(marker not in marks, "case already counted in this profile")
        data={"reference":first,"port":second}
        if "phase" in c["rust"]: data["execution_phase"]=c["rust"]["phase"]
        if second=="failed": data["failure"]=c["rust"].get("failure","not provided by reporter")
        marks[marker]=data
        counts[second]+=1;seen.add(key)
    require(seen==set(expected) and (len(seen),len(seen),counts["passed"])==(r["total"],r["reference_passed"],r["native_passed"]),"incomplete or inconsistent original outcomes")
    return counts

def join(reports,files,original,manifest,pin):
    results={};paths=[]
    for profile in ("extract","graph"):
        path=reports/f"extended-{profile}.json"
        if not path.is_file():continue
        tool=module("qa_extended_body_runner",EXT/"run_phase8.py");r=json.loads(path.read_text())
        groups=tool.GROUPS[profile];sources=tool.pinned_tests(original,pin,tuple(groups))
        adapters=[EXT/(profile+"-adapter.mjs"),*tool.SUPPORT[profile].values()]
        binary=manifest["extraction_probe_sha256" if profile=="extract" else "binary_sha256"]
        require(r["profile"]==profile and r["binary_sha256"]==binary and r["upstream"]==pin,"extended suite subject/profile mismatch")
        require(r["describes"]=={k:list(v) for k,v in groups.items()} and r["inputs_sha256"]=={n:hashlib.sha256(b).hexdigest() for n,b in sources.items()},"extended suite source scope changed")
        require(r["adapters_sha256"]=={p.name:digest(p) for p in adapters},"extended body adapter mismatch")
        marker="unchanged_extended_"+profile
        results[marker]=bind(files,r,tool.select(original,sources,profile),marker)
        paths.extend([path,*adapters,EXT/"run_phase8.py",EXT/"select.cjs"])
    path=reports/"resolution-bodies.json"
    if path.is_file():
        r=json.loads(path.read_text())
        adapter=RES/"adapter.mjs";selector=RES/"sites.cjs"
        source=files["__tests__/resolution.test.ts"]["source_sha256"]
        require(r["upstream"]==pin and r["binary_sha256"]==manifest["binary_sha256"] and r["adapter_sha256"]==digest(adapter) and r["selection_sha256"]==digest(selector) and r["source_sha256"]==source,"unbound resolution-suite source, selector, adapter or product")
        audit={RES/"run.py":"runner_sha256",VERIFY/"portable_bodies/run.py":"lane_sha256",RES/"body_manifest.json":"manifest_sha256"}
        verify_contract_digests(r,audit)
        selected=json.loads(subprocess.check_output(["node",selector,original],text=True))
        require(selected==json.loads((RES/"body_manifest.json").read_text()),"original declarations differ from frozen manifest")
        expected={(c["file"],c["title"]):c for c in selected["cases"]}
        require(selected["groups"]==r["groups"] and len(expected)==len(selected["cases"]),"incorrect resolution suite declaration set")
        for c in r["cases"]:
            item=c["rust"];phase=item.get("phase")
            require((item["status"]=="passed" and phase=="body_asserted") or (item["status"]=="failed" and phase in ("body_assertion_failed","native_index_refused_before_assertions")),"missing resolution execution phase")
            require(c["reference"].get("phase")=="body_asserted","original resolution assertions not confirmed")
        marker="unchanged_resolution_body"
        results[marker]=bind(files,r,expected,marker)
        paths.extend([path,adapter,selector,*audit])
    return results,paths
