#!/usr/bin/env python3
"""Source-truth gate on 81 pinned fixtures. Raw inclusion is a separate, unchanged measurement."""
from collections import Counter
import hashlib
import json
from pathlib import Path
import re

from check_reference import PIN, SETS, measure

HERE = Path(__file__).resolve().parent
GOLD = HERE / "20be570/adjudicated.json"
GOLD_SHA256 = "51d19bc9e9a085ffcef77fda3a9dfdf10084c1202b0196e56e417e070c949171"
SYNTHESIS = "synthesis-all-static.json"
TESTS = {
    "mediatr-dispatch":"bridges Send/Publish to the matching Handle across inline, local, and param arg forms",
    "vuex-dispatch":"bridges namespaced dispatch + local commit to the right store handler, excluding an api collision",
    "celery-dispatch":"bridges .delay()/.apply_async() to decorated tasks, ignoring non-task and canvas dispatch",
}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def canonical(obj):
    # JSON equality is type-sensitive (Python's True == 1 is not sufficient).
    return json.dumps(obj,sort_keys=True,ensure_ascii=False,separators=(",",":"))


def reviewed_controls():
    raw = GOLD.read_bytes()
    require(hashlib.sha256(raw).hexdigest() == GOLD_SHA256,"historical adjudication receipt changed")
    gold = json.loads(raw)
    require(gold["reference"] == PIN, "historical reference drift")
    return gold["cases"]


def evaluate(inputs, historical, static, cli, digest, semantic=None, navigation=None):
    require(re.fullmatch(r"[a-f0-9]{64}", digest), "invalid candidate executable digest")
    reference = reviewed_controls()
    indexed = {r["case"]:r for r in reference}
    require(len(reference) == len(indexed) == 6 and
            set(indexed) == set(TESTS) | {k+"/repaired" for k in TESTS}, "unexpected control inventory")
    for result in (static,cli):
        require(result.get("binary_sha256") == digest and result.get("reference") == PIN,
                "control report belongs to a different executable/reference")
    require(canonical(static["cases"]) == canonical(reference),
            "six graph controls differ: fixture bytes, endpoints, source reason, repair, abstention, or tagged extras")
    expected = [{"case":row["case"],"input_sha256":row["input_sha256"],"answers":[
        {"pair":c["pair"],"present":c["truth"]=="supported"} for c in row["controls"]]} for row in reference]
    require(canonical(cli["cases"]) == canonical(expected),
            "live CLI failed a positive, abstention, repaired edge, identity or fixture control")

    # A row's first-missing witness is sufficient ONLY when precisely one relationship is absent.
    # All other identities, categories and denominators are required without exceptions.
    explained, failures, metrics = [], [], {}
    # Prior three-control evaluator stays independently usable for historical receipts.
    # Release runner always supplies freshly measured additional controls.
    domains={};additional=[];semantic_gaps=[]
    if semantic is not None:
        from semantic_policy import assess
        domains,additional,semantic_gaps=assess(semantic,digest)
        failures.extend(semantic_gaps)
    if navigation is not None:
        from semantic_navigation import evaluate as navigation_controls
        newest,corrections,issues=navigation_controls(navigation,digest)
        require(not (domains.keys() & newest.keys()), "overlapping semantic evidence domains")
        domains.update(newest);additional.extend(corrections);failures.extend(issues)
    consumed=set()
    raw_pass = True
    require(set(inputs)==set(historical)==set(SETS),"missing or unexpected raw fixture bundle")
    for name,(count,groups) in SETS.items():
        report = inputs[name]
        gaps, totals = measure(report, historical[name], count, groups, digest)
        raw_pass &= not gaps and bool(totals) and all(found==n for found,n in totals.values()) and any(n>0 for _,n in totals.values())
        if gaps:
            failures.append(f"{name}: {len(gaps)} projects not indexed")
        if not any(n > 0 for _,n in totals.values()):
            failures.append(f"{name}: no measured reference edges")
        metrics[name] = totals
        for row in report["cases"]:
            if (row.get("rust") if name==SYNTHESIS else row.get("port")) != "indexed":
                continue
            facts=row["observed"] if name==SYNTHESIS else {k:row[k] for k in groups}
            for category,obs in facts.items():
                missing=obs["reference"]-obs["found_in_rust" if name==SYNTHESIS else "exact"]
                identity=(name,row.get("suite") or "frameworks-integration.test.ts",row["test"],category)
                if identity in domains:
                    fresh,missing_pairs,admitted=domains[identity]; consumed.add(identity)
                    require(canonical(fresh)==canonical(obs) and len(missing_pairs)==missing,"fresh natural-pair measurements contradict raw counts, relaxed match, or missing witness")
                    for unknown in sorted(missing_pairs-admitted):
                        failures.append(f"{row['suite']}: {row['test']} [{category}]: unadmitted {unknown}")
                    continue
                if not missing:
                    continue
                if (name!=SYNTHESIS or category not in TESTS or row["suite"]!=category+"-synthesizer.test.ts"
                        or row["test"]!=TESTS[category] or row["files"]!=indexed[category]["input_sha256"]):
                    failures.append(f"{row.get('suite','')}: {row['test']} [{category}]: {missing} unmatched")
                    continue
                fixture=indexed[category]
                forbidden=[c["pair"] for c in fixture["controls"] if c["truth"]!="supported"]
                require(len(forbidden)==1, "control must establish exactly one reviewed abstention")
                if missing!=1 or canonical(obs.get("one_missing"))!=canonical(forbidden[0]):
                    failures.append(f"{category}: unreviewed relationship or more than one omission")
                    continue
                explained.append({"case":category,"pair":forbidden[0],"reason":fixture["reason"]})
    if consumed!=set(domains):
        failures.append("a required semantic domain was not independently measured")
    if Counter(r["case"] for r in explained)!=Counter(TESTS.keys()):
        failures.append("did not observe exactly one reviewed omission per exact source fixture")
    return {
        "reference":PIN,"binary_sha256":digest,"raw_reference_metrics":metrics,
        "reviewed_source_omissions":explained,"additional_verified_source_relationships":additional,"other_failures":failures,
        "source_truth_pass":not failures,"raw_inclusion_pass":raw_pass,
        "scope":"Exact known source controls plus all other reference inclusions on these 81 fixtures. "
                "Not all port-only edges, deployed framework execution, whole-program accuracy or overall parity.",
    }
