#!/usr/bin/env python3
"""Check all predeclared candidate mutations, without treating compile errors or timeouts as kills."""
import argparse
import json
from pathlib import Path
import re

# Independent contract: accidentally dropping a case from the runner cannot shrink the denominator.
WORKSPACE = frozenset("""
publish/stale-revision scope/ambiguous-scip-out scope/ambiguous-scip-in search/max-results
search/retained-migration publication/partial-scip privacy/retention scip/reads-versus-call
config/oversized config/embedded-repo-whitelist http/invalid-bearer http/no-cookie-origin
lifecycle/foreign-client-entry lifecycle/exclusive-writer publish/stale-provenance
sdk/sql-cancel scip/ambiguous-suffix graph/frontier-lookahead lifecycle/filter-sensitive-git
""".split())
ADAPTER = frozenset(["tool_allowlist","receive_limit","result_limit"])


def exact_rows(rows, key, expected):
    if not isinstance(rows, list) or any(not isinstance(row, dict) for row in rows):
        raise ValueError("invalid mutation report rows")
    if len(rows) != len(expected) or {row.get(key) for row in rows} != expected:
        raise ValueError("changed, missing, or duplicated mutation cases")


def verify(workspace, adapter, revision):
    if (not re.fullmatch(r"[a-f0-9]{40}", revision)
            or workspace.get("commit") != revision or adapter.get("revision") != revision):
        raise ValueError("mutation reports are not from this candidate commit")
    if workspace.get("suite") != "current":
        raise ValueError("the current workspace suite is required")
    exact_rows(workspace.get("results"), "mutation", WORKSPACE)
    exact_rows(adapter.get("results"), "name", ADAPTER)
    for row in workspace["results"]:
        tests = row.get("failing_tests")
        if (row.get("state") != "killed" or not isinstance(tests, list) or not tests
                or not all(isinstance(t,str) and t.strip() for t in tests)):
            raise ValueError(f"{row['mutation']}: no failing regression test")
    for row in adapter["results"]:
        if row.get("baseline") != "passed" or row.get("outcome") != "killed" or not row.get("test"):
            raise ValueError(f"{row['name']}: no green baseline and failing mutated test")
    print(f"{len(WORKSPACE)} workspace + {len(ADAPTER)} adapter cases killed; selected faults, not whole-program adequacy")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--revision", required=True)
    parser.add_argument("workspace", type=Path)
    parser.add_argument("adapter", type=Path)
    opt = parser.parse_args()
    verify(json.loads(opt.workspace.read_text()), json.loads(opt.adapter.read_text()), opt.revision)


if __name__ == "__main__":
    main()
