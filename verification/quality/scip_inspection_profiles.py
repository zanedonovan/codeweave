"""Exact source-only SCIP inspection declarations; distinct archive-plus-SDK subject."""
ROLE = "mixed-archive-scip-probe"
SCOPE = "held candidate archive CLI + actual scip_inspect public SDK; source-local wire/header inspection only"
PROBE_SOURCE = "crates/indexer/examples/scip_inspect.rs"
PROBE_SOURCE_SHA256 = "9341ee871f0eecba95b459a4d757c58a648a486df19be24a8ab0d4b5ee050609"
COUNT_NAME = "scip-inspection-counts.jsonl"
COPIES = {"adapter.mjs": "quality/scip_inspection_adapter.mjs"}
DRIVERS = [
    "quality/scip_inspection_profiles.py",
    "quality/scip_inspection_audit.cjs",
    "quality/scip_inspection_adapter.mjs",
    "quality/scip_inspection_adapter.test.mjs",
    "quality/scip_inspection_lane.py",
    "quality/scip_inspection_assertions.mjs",
    "quality/scip_inspection_probe.py",
    "quality/stage_scip_inspection_probe.py",
    "quality/library_probe.py",
    "quality/context_archive_lane.py",
]
SHARDS = {
    "scip-wire-inspection": (
        "scip-adapter", [154, 160, 165, 170, 176, 188, 195, 218],
        "12595efeb3c86dac0f95cbd2c87058df18509feebd9a3019b729b38be7286368",
        "5c899ba18bf758c5c2d28806151ea70c1ad8f274574d37406415361a409901a4",
        ("../src/extraction/grammars", "../src/extraction/scip-adapter", "../src"),
    ),
    "scip-symbol-header": (
        "symbol-parser", [13, 28, 36, 41, 48, 55],
        "6e76477d4e04ebac3ebbfa7aa86f5853024d1c5eac2323ded12f88d53672f9ca",
        "ef9fb9e42572cfb2d66eeec3d88a7a9842ae56a41f183c2c4dc4fd185efa0a9c",
        ("../src/registry/symbol-parser",),
    ),
}
def profiles():
    result = {}
    seen = set()
    for name, (file, lines, source, manifest, aliases) in SHARDS.items():
        keys = {(file, n) for n in lines}
        if lines != sorted(set(lines)) or seen.intersection(keys):
            raise ValueError("duplicate or noncanonical SCIP declaration")
        seen.update(keys)
        result[name] = dict(
            subject=ROLE, family="scip-inspection", runner="quality/scip_inspection_runner.py",
            selector="quality/phase16_sites.cjs", sources={file: source},
            sites={file: lines}, manifest=manifest, count=len(lines),
            declarations=len(lines), aliases=aliases, drivers=DRIVERS, copies=COPIES,
        )
        if name == "scip-wire-inspection":
            result[name]["unsupported_contracts"] = {
                ("scip-adapter.test.ts", 218): "strict conflicting-document refusal; original expects later input wins",
            }
    if len(seen) != 14:
        raise ValueError("wrong SCIP inspection census")
    return result
