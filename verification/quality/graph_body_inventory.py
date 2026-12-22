"""Bind full graph and declaration test groups to source, work done and exact artifacts."""
import hashlib
import json
import subprocess
from collections import Counter
from pathlib import Path

from scoped_body_inventory import PIN, attach, require

VERIFICATION = Path(__file__).resolve().parents[1]
LANE = "portable_bodies/run.py"
GROUP_SELECTOR = "extended_bodies/select.cjs"
SUITE_SELECTOR = "file_views/sites.cjs"
GROUPS = {
    "graph": {"graph": None},
    "java": {"sync-bridge-resynthesis": ["sync bridge re-synthesis"]},
    "bindings": {"function-ref": ["Function-as-value capture (#756)"], "value-reference-edges": ["value-reference edges"]},
    "navigation": {"mcp-files-path-normalization": None, "same-name-disambiguation": None},
}
COUNTS = {"graph": [32], "java": [3], "bindings": [20, 29], "navigation": [13, 6]}
# Harness keys are paths relative to verification/. For full graph, the producer uses repo-relative paths.
SUPPORT = {
    "graph": ["graph_bodies/run.py", "graph_bodies/adapter.mjs", "extended_bodies/graph-adapter.mjs", "portable_bodies/adapter.mjs", LANE, SUITE_SELECTOR],
    "java": ["java_dispatch_sync/run.py", "java_dispatch_sync/adapter.mjs", LANE, GROUP_SELECTOR],
    "bindings": ["value_bindings/run.py", "value_bindings/adapter.mjs", "portable_bodies/adapter.mjs", LANE, GROUP_SELECTOR],
    "navigation": ["scoped_navigation/original.py", "scoped_navigation/adapter.mjs", "config_navigation/adapter.mjs", LANE, "scoped_navigation/sites.cjs"],
}

def sha(data):
    return hashlib.sha256(data).hexdigest()

def select(profile, upstream):
    groups = GROUPS[profile]
    sources = {n: subprocess.check_output(["git", "-C", upstream, "show", f"{PIN}:__tests__/{n}.test.ts"]) for n in groups}
    full = all(g is None for g in groups.values())
    selector = VERIFICATION / ("scoped_navigation/sites.cjs" if profile == "navigation" else (SUITE_SELECTOR if full else GROUP_SELECTOR))
    payload = {n + ".test.ts": b.decode() if full else {"source": b.decode(), "groups": groups[n]} for n, b in sources.items()}
    manifest = json.loads(subprocess.check_output(["node", selector, upstream], input=json.dumps(payload).encode()))
    rows = {(x["file"], x["title"]): x for x in manifest}
    counts = [sum(x["file"] == n + ".test.ts" for x in manifest) for n in groups]
    require(len(rows) == len(manifest) and counts == COUNTS[profile], "incorrect pinned graph selection: " + profile)
    return rows, {n: sha(b) for n, b in sources.items()}

def identities(profile, report, manifest):
    cli = {"graph": "cli_sha256", "java": "binary_sha256", "bindings": "binary_sha256", "navigation": "native_sha256"}[profile]
    subject = manifest.get("binary_sha256")
    require(isinstance(subject, str) and len(subject) == 64 and all(n in "0123456789abcdef" for n in subject), "missing or invalid CLI digest")
    require(report.get("upstream") == PIN and report.get(cli) == subject, "wrong original or native CLI")
    if profile == "graph":
        require(report.get("sdk_probe_sha256") == manifest.get("graph_probe_sha256") and isinstance(manifest.get("graph_probe_sha256"), str) and len(manifest["graph_probe_sha256"]) == 64 and manifest["graph_probe_sha256"] != subject, "wrong local graph SDK probe")
    expected = {p: sha((VERIFICATION / p).read_bytes()) for p in SUPPORT[profile]}
    field = {"graph": "source_sha256", "java": "transport_sha256", "bindings": "harness_sha256", "navigation": "harness_sha256"}[profile]
    if profile == "graph":
        expected = {"verification/" + p: v for p, v in expected.items()}
    require(report.get(field) == expected, "wrong source/adapter/transport for " + profile)

def attach_navigation(data, rows, files, marker):
    by_key = {(c["file"], c["title"]): c for c in data["cases"]}
    require(by_key.keys() == rows.keys() and len(by_key) == len(data["cases"]), "incorrect full navigation assertion set")
    require(data.get("sdk_transport_sha256") == sha((VERIFICATION/"config_navigation/adapter.mjs").read_bytes()), "wrong navigation SDK transport")
    counts = Counter()
    sites = {}
    for pair, selected in rows.items():
        c = by_key[pair]
        require((c.get("line"), c.get("expect_sites")) == (selected["line"], selected["expect_sites"]), "incorrect navigation declaration or assertions")
        entry = files["__tests__/"+c["file"]]["cases"]
        matches = [x for x in entry if x["line"] == c["line"]]
        require(len(matches) == 1, "unmapped navigation declaration")
        site = matches[0]
        if c["file"] == "mcp-files-path-normalization.test.ts" and c["line"] == 70:
            require(site["title"] == chr(96)+"treats path=${JSON.stringify(rootish)} as project root"+chr(96), "wrong root-loop declaration")
        else:
            require(c["title"] == site["title"] or c["title"].endswith(" "+site["title"]), "wrong ordinary navigation declaration")
        ref, port = c["reference"], c["native"]
        require(ref["status"] == "passed" and port.get("status") in ("failed", "passed"), "unsupported navigation result")
        if port["status"] == "failed": require(bool(port.get("failure")), "unexplained navigation failure")
        evidence = site.setdefault("evidence", {})
        slot = (c["file"], c["line"])
        if slot not in sites:
            require(marker not in evidence, "navigation profile already joined")
            sites[slot] = evidence[marker] = []
        sites[slot].append({"runtime_title":c["title"], "reference":ref, "port":port})
        counts["paired"] += 1
        counts["passed"] += int(port["status"] == "passed")
    require(len(sites) == 13 and len(sites.get(("mcp-files-path-normalization.test.ts", 70), [])) == 7, "incorrect parameter-to-declaration cardinality")
    return counts

def join(reports, files, upstream, manifest):
    paths, markers = [], {}
    required = manifest.get("required_graph_body_profiles", [])
    require(isinstance(required, list) and set(required) <= GROUPS.keys(), "unknown required graph profile")
    for profile in GROUPS:
        path = reports / ("declared-" + profile + ".json")
        if not path.is_file():
            require(profile not in required, "missing required graph profile: " + profile)
            continue
        data = json.loads(path.read_bytes())
        identities(profile, data, manifest)
        rows, sources = select(profile, upstream)
        source_key = {"graph": "suite_sha256", "java": "inputs_sha256", "bindings": "pinned_sources", "navigation": "suites_sha256"}[profile]
        require(data.get(source_key) == (sources["graph"] if profile == "graph" else sources), "unbound original source")
        if profile == "java":
            digest = sha(json.dumps([rows[k] for k in sorted(rows)], sort_keys=True, separators=(",", ":")).encode())
            require(data.get("describes") == GROUPS[profile]["sync-bridge-resynthesis"] and data.get("manifest_sha256") == digest, "wrong Java sync selection")
        marker = "unchanged_declared_" + profile
        counts = (attach_navigation(data, rows, files, marker) if profile == "navigation" else attach("declared", data, rows, files, marker))
        if profile == "bindings":
            for n, target in zip(GROUPS[profile], COUNTS[profile]):
                cc = [c for c in data["cases"] if c["file"] == n + ".test.ts"]
                reported = {"count": target, "reference": target, "rust": sum(c["rust"]["status"] == "passed" for c in cc)}
                require(data.get("groups", {}).get(n) == reported, "incorrect binding subtotal")
        markers[marker] = counts
        paths.extend([path, *(VERIFICATION / p for p in SUPPORT[profile])])
    return markers, paths
