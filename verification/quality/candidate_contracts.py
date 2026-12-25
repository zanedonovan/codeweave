#!/usr/bin/env python3
"""Check inventories and identity in the live candidate CLI, graph and checkout-authority reports."""
import argparse,hashlib,json
from pathlib import Path
HERE=Path(__file__).resolve().parent
PROJECT="f8a0bbff584dd5c055d02b44dff6852efa7d3f27"
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
SNAPSHOTS={"cli-predicates": "d7186ea798b73bcd399d9c1899ff0aa4ffd80b8ce94e52acc82f1ae54bb56479",
           "graph":"b52684592100b3d7fea93ba652d28e48c3b8e055c07308c856abd9ed1c008b5c"}
def sha(b):return hashlib.sha256(b).hexdigest()
def need(value,msg):
    if not value: raise ValueError(msg)
def original(kind):
    file=HERE/"public-repo"/("f8a0bbf.json" if kind=="graph" else "f8a0bbf-cli-predicates.json")
    data=file.read_bytes();need(sha(data)==SNAPSHOTS[kind],"expected inventory changed")
    return json.loads(data)
def cli(report,digest,profile,rc):
    need(report["reference"]==PIN and report["binary_sha256"]==digest and report["port_profile"]==profile,"candidate/reference/profile mismatch")
    old=original("cli-predicates")["cases"];cases=report["cases"];need(len(cases)==len(old)==8,"wrong CLI case count")
    for record,want in zip(cases,old,strict=True):
        for k in ("file","test","inputs_sha256","original_source_sha256","reference_predicates"):
            need(record[k]==want[k],f"changed fixture/predicate: {k}")
        need(record["reference_passed"] is True and all(v is True for v in record["reference_predicates"].values()),"original predicate failed")
        parts=record["port_predicates"]
        need(parts.keys()==record["reference_predicates"].keys() and all(type(v) is bool for v in parts.values()),"missing/invalid port predicate")
        need(record["port_passed"] is all(parts.values()),"incorrect case verdict")
    passes=sum(r["port_passed"] for r in cases)
    need(rc==int(passes!=8),"unexpected process status for measured CLI outcomes")
    if profile=="upstream-local":need(passes==8,"an explicit original CLI predicate failed")
    return f"{profile}: {passes}/8 (native similarity is informational; native JSON has separate tests)"
def graph(report,digest):
    old=original("graph")
    need(report["input_commit"]==PROJECT and report["upstream"]==PIN and report["binary_sha256"]==digest,"public project/candidate mismatch")
    need(report["completed"] is True and not report["execution_failures"] and report["source_truth_pass"] is True and not report["source_truth_failures"],"strict graph run failed")
    scopes=report["scopes"];need(scopes.keys()==old["scopes"].keys()=={"scoped","full"},"incomplete public corpus")
    for s,row in scopes.items():
        before=old["scopes"][s]
        need(row["git_tree"]==before["git_tree"] and row["manifest"]==before["manifest"],"changed public input")
        need(all(row["initial"][engine]["exit"]==0 for engine in ("reference","port")) and row["initial"]["port"]["published"] is True,"graph never published")
        got=row["graph"]["source_controls"]; want=before["graph"]["source_controls"]
        need(len(got)==len(want)==4,"incomplete source controls")
        for a,b in zip(got,want,strict=True):
            for k in ("name","expected","source","target","evidence","reference"):
                need(a[k]==b[k],f"changed source truth: {k}")
            need(a["port"] is a["expected"],f"wrong graph edge for {a['name']}")
        impact=row["test_impact"]
        expected_test="crates/core/tests/graph_store.rs"
        need(impact["changed"]=="crates/core/src/store.rs" and impact["expected_test"]==expected_test
             and impact["test_sha256"]=="da6bf9f8b60614f92041887228c6ffc4a265244424d1da3268eb40290d041ce1"
             and impact["import_line"]==1 and impact["use_line"]==52,"changed source-backed impact control")
        for engine in ("reference","port"):
            result=impact[engine];need(result["exit"]==0 and isinstance(result["tests"],list) and result["found"] is (expected_test in result["tests"]),"missing or inconsistent impact observation")
        need(impact["port"]["found"] is True,f"{s}: genuine Rust integration test impact missing")
    qs=scopes["scoped"]["queries"]
    need(set(qs)=={"reference","port"},"missing public CLI observations")
    for rows in qs.values():
        need(set(rows)=={"query","explore","callees","affected"} and all(x["exit"]==0 for x in rows.values()),"missing successful CLI read")
        need(all(rows[k]["returned_expected_declaration"] is True for k in ("query","callees")) and all(rows["explore"][k] is True for k in ("contains_selected_path","contains_definition_source")),"lost source/target")
    need("crates/core/tests/graph_store.rs" in qs["port"]["affected"]["affected_tests"],"genuine Rust dependent test missing")
    return "full + scoped pinned public tree, 8 source-grounded edge observations, required Rust test impact passed"
AUTHORITY_INPUTS = (
    "crates/cli/src/compat/checkout.rs",
    "verification/quality/checkout/authority.rs",
    "crates/cli/src/root_guard.rs",
    "crates/indexer/src/checkout_identity.rs",
    "crates/indexer/src/lib.rs",
    "crates/indexer/src/selective.rs",
)


def authority_inputs(root):
    """Bind exact production/test modules and current public/internal production wiring."""
    return {path: sha((root / path).read_bytes()) for path in AUTHORITY_INPUTS}


def authority(report,root):
    inventory={"same_file_bytes":"changed_bytes_are_rejected_after_open","no_symlink_component":"link_to_matching_bytes_is_not_a_file_entitlement","directory_identity":"replacement_is_a_different_checkout"}
    rows=report["results"];need(len(rows)==3 and {r["name"]:r["test"] for r in rows}==inventory,"authority mutation inventory changed")
    need(all(r["unmodified"]=="passed" and r["outcome"]=="killed" for r in rows),"surviving/unviable authority mutation")
    need(report["inputs"] == authority_inputs(root), "authority source mismatch")
    return "3/3 named selected authority mutations killed (isolated exact production modules)"
def main():
    p=argparse.ArgumentParser(description=__doc__);sub=p.add_subparsers(dest="check",required=True)
    for k in ("cli","graph","authority"):
        q=sub.add_parser(k);q.add_argument("report",type=Path)
        if k!="authority":q.add_argument("binary",type=Path)
        if k=="cli":q.add_argument("profile",choices=["native","upstream-local"]);q.add_argument("exit_code",type=int)
    a=p.parse_args();r=json.loads(a.report.read_text())
    if a.check=="authority":print(authority(r,HERE.parents[1]))
    else:
        d=sha(a.binary.read_bytes())
        print(graph(r,d) if a.check=="graph" else cli(r,d,a.profile,a.exit_code))
if __name__=="__main__":main()
