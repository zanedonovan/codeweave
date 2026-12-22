#!/usr/bin/env python3
"""Index pinned Vitest declaration sites and join them to identifiable paired measurements.

This does not run or count all original assertions. A graph projection on the same
source is different from executing the original Vitest suite against a Rust adapter.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
PROJECT = HERE.parents[1]
PIN = "0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
PROJECT_REPORTS = ["synthesis-all-static.json", "framework-integrations.json", "native-and-app.json"]


def load(path):
    return json.loads(path.read_text())


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


PORTABLE_COUNTS = {"include-config": 7, "exclude-config": 4, "extension-mapping": 2, "android-res-exclusion": 1}
PORTABLE_GROUPS = {
    "include-config": "include behavior — scanDirectory force-indexes gitignored source",
    "exclude-config": "exclude behavior — scanDirectory drops excluded paths (#999)",
    "extension-mapping": "custom extension → language mapping (#906) indexAll honors spannercg.json end-to-end",
    "android-res-exclusion": "Android resource XML exclusion (#1047)",
}



def mark_portable(report, files, binary, adapter_hash):
    """Attach genuine unchanged-original body outcomes to exact source declaration sites."""
    if report["upstream"] != PIN or report["binary_sha256"] != binary or report["port_adapter_sha256"] != adapter_hash:
        raise ValueError("portable verification inputs differ from this snapshot")
    expected = {"__tests__/" + name + ".test.ts": count for name, count in PORTABLE_COUNTS.items()}
    digests = {name: files["__tests__/" + name + ".test.ts"]["source_sha256"] for name in PORTABLE_COUNTS}
    if report["original_test_sha256"] != digests:
        raise ValueError("portable verification source differs from the original suite bytes")
    selected = {
        ("__tests__/" + name + ".test.ts", row["full_title"])
        for name, group in PORTABLE_GROUPS.items()
        for row in files["__tests__/" + name + ".test.ts"]["cases"]
        if row.get("full_title") == group + " " + row["title"]
    }
    counts, matched, statuses = Counter(), set(), Counter()
    for case in report["cases"]:
        name, title = case["file"], case["test"]
        if (name, title) not in selected or (name, title) in matched:
            raise ValueError("duplicated or out-of-scope original body")
        candidates = [site for site in files[name]["cases"] if site.get("full_title") == title]
        if len(candidates) != 1:
            raise ValueError("original test title is not uniquely linked: " + title)
        ref, port = case["reference"]["status"], case["rust"]["status"]
        if ref != "passed" or port not in ("passed", "failed"):
            raise ValueError("reference or native body did not produce a valid assertion outcome")
        candidates[0].setdefault("evidence", {})["unchanged_vitest_body"] = {"reference": ref, "port": port}
        counts[name] += 1
        statuses[port] += 1
        matched.add((name, title))
    if counts != expected or matched != selected:
        raise ValueError("incomplete original body selection")
    return statuses


def mark_extraction(report, files, manifest, selected, adapter_hash, helper_hash):
    """Match unconditional extraction bodies to all pinned AST sites in their selected groups."""
    if (report["upstream"] != PIN or report["probe_sha256"] != manifest["extraction_probe_sha256"]
            or report["adapter_sha256"] != adapter_hash or report["probe_source_sha256"] != helper_hash):
        raise ValueError("unbound source-local probe, helper or adapter")
    suites = {name[:-8]: files["__tests__/" + name]["source_sha256"]
              for name, title in selected}
    if report["test_sha256"] != suites:
        raise ValueError("source-local upstream test bytes changed")
    outcomes, seen = Counter(), set()
    for case in report["cases"]:
        key = case["file"], case["title"]
        expected = selected.get(key)
        if key in seen or expected is None or any(case[k] != expected[k] for k in ("line", "expect_sites")):
            raise ValueError("unmatched or repeated extraction body")
        seen.add(key)
        sites = [s for s in files["__tests__/"+key[0]]["cases"]
                 if s["line"] == case["line"] and key[1].endswith(" "+s["title"])]
        if len(sites) != 1:
            raise ValueError("ambiguous extraction body in declaration census")
        first, second = case["reference"]["status"], case["rust"]["status"]
        if first != "passed" or second not in ("passed","failed"):
            raise ValueError("invalid source-local test outcome")
        sites[0].setdefault("evidence", {})["unchanged_extraction_body"] = {"reference":first,"port":second}
        outcomes[second] += 1
    if seen != set(selected) or (report["total"],report["reference_passed"],report["native_passed"]) != (len(seen),len(seen),outcomes["passed"]):
        raise ValueError("incomplete or inconsistent source-local body outcomes")
    return outcomes


def inventory(original, reports):
    rev = subprocess.check_output(["git", "-C", original, "rev-parse", "HEAD"], text=True).strip()
    if rev != PIN:
        raise ValueError("unrecognized upstream reference")
    subprocess.run(["git", "-C", original, "diff", "--quiet", "HEAD", "--", "__tests__", "vitest.config.ts"], check=True)
    portable = reports/"portable-bodies.json"
    titles = ["--portable-titles"] if portable.exists() else []
    suites = json.loads(subprocess.check_output(["node", HERE/"test_declarations.cjs", original, *titles], text=True))
    files = {f: {"source_sha256": sha(original/f), "cases": sites} for f,sites in suites.items()}
    manifest = load(reports/"manifest.json")
    binary = manifest["binary_sha256"]
    fixtures = PROJECT/"crates/extract/tests"
    totals = Counter()
    unmapped = Counter()

    def mark(row, code, info=None):
        refs = row.setdefault("evidence", {})
        if info is None:
            refs[code] = True
        else:
            refs.setdefault(code, []).append(info)

    def locate(source, title=None, line=None):
        sites = suites.get(source, [])
        if line is None:
            found = [s for s in sites if s["title"] == title]
        else:
            found = [s for s in sites if s["line"] <= line <= s["end"]]
        if len(found) != 1:
            return None
        return found[0]

    for filename in PROJECT_REPORTS:
        report = load(reports/filename)
        if (report.get("upstream") or report.get("reference")) != PIN or report["binary_sha256"] != binary:
            raise ValueError("unbound project measurement: "+filename)
        groups = {}
        for case in report["cases"]:
            suite = case.get("suite") or "frameworks-integration.test.ts"
            site = locate("__tests__/"+suite, title=case["test"])
            if not site:
                raise ValueError(f"{suite}: ambiguous/missing original declaration: {case['test']}")
            if "observed" in case:
                expected = sum(o["reference"] for o in case["observed"].values())
                covered = sum(o["found_in_rust"] for o in case["observed"].values())
                observed = {"tagged": [covered, expected]}
                status = case["rust"]
            else:
                observed = {k:[case[k]["exact"],case[k]["reference"]]
                            for k in ("cross_file","route_out","reference_synthesis")}
                expected = max([v[1] for v in observed.values()], default=0)
                status = case["port"]
            quality = ("index-failed" if status != "indexed" else "no-positive-extracted" if not expected
                       else "all-measured-positives-present" if all(a==b for a,b in observed.values())
                       else "missing-measured-positive")
            # An empty subset or all positives present cannot prove an original no-false-positive assertion.
            mark(site, "paired_project", {"report": filename, "observed": observed, "scope": quality})
            totals["project:"+quality] += 1

    frozen_diff = load(fixtures/"vitest-known-differences.json")
    for shard in sorted((fixtures/"vitest-corpus").glob("cases-*.jsonl")):
        for record in map(json.loads, shard.read_text().splitlines()):
            status = "tracked-difference" if record["id"] in frozen_diff else "normalized-exact"
            site = locate(record["origin"], line=record["line"])
            if site:
                mark(site,"raw_parse",{"id":record["id"], "status":status})
            else:
                unmapped["raw_parse"] += 1
            totals["raw_parse:"+status] += 1

    for record in load(fixtures/"vitest-cfnptr-sweep.json")["fixtures"]:
        site = locate(record["origin"], line=record["line"])
        if site: mark(site,"intermediate_c_sweep",record["line"])
        else: unmapped["intermediate_c_sweep"] += 1
        totals["c_sweep_samples"] += 1
    for record in load(fixtures/"standalone-origin.json")["fixtures"]:
        site = locate(record["source"], line=record["firstLine"])
        if site: mark(site,"specialist_parse", record["name"])
        else: unmapped["specialist_parse"] += 1
        totals["specialist_samples_with_explicit_origin"] += 1
    previous=load(HERE/"upstream-integration-results.json")
    for group in previous["files"]:
        for record in group["tests"]:
            site = locate("__tests__/"+group["file"],title=record["name"])
            if site: mark(site,"reference_tests_run",record["status"])
            else: unmapped["reference_tests_run"] += 1
    # Some prior reports predate the optional whole-assertion CLI replay.
    cli_report = reports / "cli-assertions.json"
    if cli_report.exists():
        cli = load(cli_report)
        if cli["binary_sha256"] != binary or cli["reference"] != PIN:
            raise ValueError("unbound original CLI assertions")
        for c in cli["cases"]:
            site = locate(c["file"], title=c["test"])
            if not site: raise ValueError(f"unmatched original CLI case {c['test']}")
            mark(site,"ported_cli_assertions",c["port_passed"])
            totals["cli_assertion_cases"] += 1
            totals["cli_assertion_cases_pass"] += int(c["port_passed"])

    if portable.exists():
        statuses = mark_portable(load(portable), files, binary, sha(PROJECT/"verification/portable_bodies/adapter.mjs"))
        totals["unchanged_vitest_body_cases"] = sum(statuses.values())
        totals["unchanged_vitest_body_pass"] = statuses["passed"]

    extraction = reports/"extraction-bodies.json"
    if extraction.exists():
        # This separate helper calls the source-local Rust library, not the public CLI.
        import sys
        sys.path.insert(0,str(PROJECT/"verification/extraction_bodies"))
        import run_extraction
        selected = run_extraction.select(original,run_extraction.pinned_tests(original,PIN,tuple(run_extraction.GROUPS)))
        report = load(extraction)
        if report["describes"] != {k:list(v) for k,v in run_extraction.GROUPS.items()}:
            raise ValueError("extraction group inventory changed")
        counts = mark_extraction(report,files,manifest,selected,
            sha(PROJECT/"verification/extraction_bodies/adapter.mjs"),sha(PROJECT/"crates/extract/examples/portable_body_probe.rs"))
        totals["unchanged_extraction_body_cases"] = sum(counts.values())
        totals["unchanged_extraction_body_pass"] = counts["passed"]

    import body_observations
    extra, extra_paths = body_observations.join(reports,files,original,manifest,PIN)
    for name, outcomes in extra.items():
        totals[name + "_cases"] = sum(outcomes.values())
        totals[name + "_pass"] = outcomes["passed"]

    import local_body_inventory
    local, local_paths = local_body_inventory.join(reports, files, original, manifest)
    extra_paths.extend(local_paths)
    for name, outcomes in local.items():
        for status, n in outcomes.items(): totals[f"local_{name}_{status}_runtime"] = n
    local_markers = tuple("unchanged_local_" + name for name in local)

    import scoped_body_inventory
    scoped, scoped_paths = scoped_body_inventory.join(reports, files, original, manifest)
    import graph_body_inventory
    declared, declared_paths = graph_body_inventory.join(reports, files, original, manifest)
    scoped.update(declared)
    extra_paths.extend(declared_paths)
    extra_paths.extend(scoped_paths)
    for name, outcomes in scoped.items():
        for status, n in outcomes.items(): totals[f"{name}_{status}_runtime"] = n

    paired=(*scoped,*local_markers,*extra,"unchanged_extraction_body","unchanged_vitest_body","paired_project","raw_parse","intermediate_c_sweep","specialist_parse","ported_cli_assertions")
    categories=Counter()
    for f,obj in files.items():
        by=Counter()
        for row in obj["cases"]:
            evidence=row.get("evidence",{})
            for k in evidence: by[k] += 1
            if any(k in evidence for k in paired): by["any_paired_observation"] += 1
            else: by["no_case_linked_paired_evidence"] += 1
        obj["counts"]=dict(by)
        categories.update(by)
        totals["files_with_any_case_linked_pair"] += int(bool(by["any_paired_observation"]))
    pathnames = [reports/f for f in PROJECT_REPORTS]+[reports/"manifest.json",fixtures/"vitest-corpus/manifest.json",
              fixtures/"vitest-known-differences.json",fixtures/"vitest-cfnptr-sweep.json",fixtures/"standalone-origin.json", HERE/"upstream-integration-results.json"]
    pathnames.extend(extra_paths)
    if extraction.exists(): pathnames += [extraction,PROJECT/"verification/extraction_bodies/adapter.mjs",PROJECT/"crates/extract/examples/portable_body_probe.rs"]
    if cli_report.exists(): pathnames.append(cli_report)
    if portable.exists(): pathnames += [portable, PROJECT/"verification/portable_bodies/adapter.mjs"]
    return {
        "reference": PIN, "product_commit":manifest["product_commit"], "binary_sha256":binary,
        "method":"Pinned original Vitest-config scope __tests__/**/*.test.ts. Static TS AST declaration sites; gated, parameterized and interpolated/loop-generated sites are not individual runtime parameter rows. Hashes identify actual compiled CLI measurements; selected project/parse probes do not execute the entire original Vitest body on Rust. Direct Rust-only tests, separate SCIP/transport/other corpora and historical original-only suites do not count as paired original assertions. No case-linked evidence here is not a proof a feature is missing.",
        "inputs_sha256":{p.name if p.parent == reports else str(p.relative_to(PROJECT)):sha(p) for p in pathnames},
        "original_test_files":len(suites), "static_declaration_sites":sum(map(len,suites.values())),
        "forms":dict(Counter(r["form"] for ls in suites.values() for r in ls)),
        "case_site_counts":dict(categories), "counts":dict(totals), "source_records_not_attributed_to_one_case":dict(unmapped),
        "files":files,
    }


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream",type=Path);parser.add_argument("reports",type=Path);parser.add_argument("--out",type=Path,required=True)
    a=parser.parse_args(); obj=inventory(a.upstream.resolve(),a.reports.resolve())
    a.out.write_text(json.dumps(obj,ensure_ascii=False,separators=(",",":"))+"\n")
    print(json.dumps({k:v for k,v in obj.items() if k not in ("files","inputs_sha256","method")},indent=2))


if __name__=="__main__": main()
