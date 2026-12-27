#!/usr/bin/env python3
"""Verify workspace coverage evidence comes from this exact clean candidate, before the 100% gate."""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path, PurePosixPath
import re
import subprocess


ROOT = Path(__file__).resolve().parents[1]
_portal_spec = importlib.util.spec_from_file_location(
    "coverage_portal_contracts", ROOT / "verification/quality/coverage_portal_controls.py")
PORTAL = importlib.util.module_from_spec(_portal_spec)
_portal_spec.loader.exec_module(PORTAL)
_cli_spec = importlib.util.spec_from_file_location(
    "coverage_cli_entrypoint_contracts", ROOT / "verification/quality/coverage_cli_entrypoints.py")
CLI_ENTRYPOINTS = importlib.util.module_from_spec(_cli_spec)
_cli_spec.loader.exec_module(CLI_ENTRYPOINTS)
# Reviewed source declarations only; LLVM reported no local executable counters.
# Changes invalidate the exception. These bytes are NOT credited as hit lines.
DECLARATIONS = {
    "crates/core/src/lib.rs": "e3734192bb9eb495694690ab96a9c2bad4f472c3895771bf053abc146ec2226d",  # module exports and literal constant
}


# This exact file contains Unix CLI argument declarations/reexports, but also
# handwritten executable fallback bodies under cfg(not(unix)). It is not a
# declaration-only exception and must be measured on a target where those
# bodies are active. Never credit these absent counters as covered.
UNIX_INACTIVE = {
    "crates/cli/src/lifecycle/daemon_control.rs":
        "4d54c36e502436bc18e730eab9221117637b92b798ee115e4d9a0fe8f93f8032",
}
SUPPORTED_UNIX_TARGETS = {
    "x86_64-unknown-linux-gnu": ("x86_64", "linux"),
    "aarch64-unknown-linux-gnu": ("aarch64", "linux"),
    "x86_64-apple-darwin": ("x86_64", "macos"),
    "aarch64-apple-darwin": ("aarch64", "macos"),
}


def exact_source(root, path, expected):
    if expected is None:
        return False
    source = root / path
    return (not source.is_symlink() and source.is_file()
            and hashlib.sha256(source.read_bytes()).hexdigest() == expected)


def check_declaration(root, path):
    return exact_source(root, path, DECLARATIONS.get(path))


def proven_unix_target(scope):
    if not isinstance(scope, dict):
        return False
    host = scope.get("host")
    if not isinstance(host, str) or host not in SUPPORTED_UNIX_TARGETS or scope.get("target") != host:
        return False
    if scope.get("cargo_argv") != [
        "cargo", "test", "--workspace", "--locked", "--target", host, "--message-format=json",
    ]:
        return False
    cfg = scope.get("rustc_cfg")
    if not isinstance(cfg, list) or not all(isinstance(item, str) for item in cfg):
        return False
    arch, os_name = SUPPORTED_UNIX_TARGETS[host]
    expected = {"unix", 'target_family="unix"', f'target_arch="{arch}"', f'target_os="{os_name}"'}
    # Conflicting target facts or a duplicate record cannot establish inactivity.
    unique = set(cfg)
    return (len(cfg) == len(unique) and expected <= unique and "windows" not in unique
            and {x for x in unique if x.startswith(("target_family=", "target_arch=", "target_os="))}
            == expected - {"unix"})


def classify_missing(report, root):
    declarations, inactive, other, absent = [], [], [], []
    for path in report["not_in_export"]:
        parts = PurePosixPath(path).parts
        production = len(parts) >= 3 and parts[0] == "crates" and parts[2] in ("src", "build.rs")
        if not production:
            other.append(path)
        elif check_declaration(root, path):
            declarations.append(path)
        elif proven_unix_target(report.get("target_scope")) and exact_source(root, path, UNIX_INACTIVE.get(path)):
            inactive.append(path)
        else:
            absent.append(path)
    return {"declarations_without_counters": sorted(declarations),
            "unix_inactive_fallback_without_counters": sorted(inactive),
            "non_production_without_counters": sorted(other),
            "unclassified_production_without_counters": sorted(absent)}


def verify_operational_controls(report, root):
    # Historical summarize-only reports retain diagnostics, not current
    # release qualification. The actual current run must bind target + controls.
    scope=report.get("target_scope")
    if not proven_unix_target(scope):
        raise ValueError("coverage run has no explicit supported Unix target proof")
    # The operational supervisor requires Linux subreaper and pidfd support.
    # An otherwise valid macOS target can classify inactive source, but cannot
    # claim that these Linux-only controls were qualified.
    if SUPPORTED_UNIX_TARGETS[scope["target"]][1]!="linux":
        raise ValueError("operational coverage controls require a Linux target")
    controls=report.get("external_controls")
    if not isinstance(controls,dict) or controls.get("all_passed") is not True:
        raise ValueError("operational coverage controls did not pass")
    rows=controls.get("controls")
    sha=controls.get("binary_sha256")
    if not isinstance(sha,str) or not re.fullmatch(r"[a-f0-9]{64}",sha):
        raise ValueError("invalid operational CLI evidence")
    # Independent reviewed roster and success counts. A reduced or reordered
    # run cannot inherit the prior operational qualification.
    scripts={"git-hooks":"verification/git_hooks28/controls.py",
             "refresh-client":"verification/refresh_client/public.py",
             "daemon-control":"verification/daemon_control29/controls.py",
             "watch-health":"verification/watch_health30/public.py",
             "watch-alias":"verification/watch_alias27/controls.py",
             "portal-navigation":"verification/portal_navigation/public.py",
             "symbol-uses":"verification/symbol_uses/public.py",
             "cli-entrypoints":"verification/cli_entrypoints/public.py"}
    counts={"git-hooks":11,"refresh-client":69,"daemon-control":14,
            "watch-health":7,"watch-alias":5,"portal-navigation":83,"symbol-uses":40,"cli-entrypoints":50}
    watch_observations={
        "watch-health":{
            "real_daemon_subscribed_after_fenced_full",
            "unrelated_repo_and_ordinary_stdio_do_not_receive_watched_receipt",
            "publication_error_does_not_invent_backend_fault",
            "failed_publication_preserves_pinned_and_fresh_graphs",
            "real_queued_repair_and_subscription_remain_distinct",
            "repaired_graph_agrees_with_independent_full_index",
            "actual_owner_stop_after_watch_activity",
        },
        "watch-alias":{
            "new_alias_without_inroot_notification_remains_unobserved",
            "full_fallback_sql_abort_old_and_fresh_reader_then_queued_repair",
            "unlink_restores_scoped_and_unselected_dirty_source_not_read",
            "manual_selected_scope_and_strict_full_default_preserved",
            "outside_symlink_and_linked_config_remain_refused",
        },
    }
    if (not isinstance(rows,list) or len(rows)!=len(scripts) or not all(isinstance(row,dict) for row in rows)
            or [row.get("name") for row in rows]!=list(scripts)):
        raise ValueError("operational coverage control roster differs")
    profile_total=0
    for row in rows:
        profiles=row.get("profiles")
        inputs=row.get("tracked_input_sha256")
        expected_inputs={scripts[row["name"]]}
        if row["name"] in ("daemon-control","watch-health"):
            expected_inputs.add("verification/mcp_scope/ordered.py")
        if row["name"] in ("portal-navigation","symbol-uses"):
            expected_inputs.add("verification/quality/public_mcp.py")
        if row["name"] == CLI_ENTRYPOINTS.LABEL:
            expected_inputs.update(CLI_ENTRYPOINTS.SUPPORT)
        if (row.get("script")!=scripts[row["name"]] or not isinstance(inputs,dict)
                or set(inputs)!=expected_inputs
                or not all(isinstance(value,str) and re.fullmatch(r"[a-f0-9]{64}",value) for value in inputs.values())
                or row.get("script_sha256")!=inputs[scripts[row["name"]]]):
            raise ValueError("invalid operational control tracked source evidence")
        # Do not accept internally consistent invented digests. The measured
        # input bytes must also match this exact candidate checkout.
        if not all(exact_source(root,path,value) for path,value in inputs.items()):
            raise ValueError("operational control tracked source differs from candidate bytes")
        leader=row.get("leader_identity")
        if (not isinstance(leader,dict) or set(leader)!={"pid","start_ticks","parent_pid"}
                or not all(type(value) is int and value>0 for value in leader.values())
                or leader["pid"]==leader["parent_pid"]):
            raise ValueError("invalid operational leader identity")
        if (row.get("binary_sha256")!=sha or row.get("passed") is not True or type(row.get("actual_rc")) is not int or row["actual_rc"]!=0
                or row.get("timed_out") is not False or row.get("ownership_verified") is not True
                or row.get("owned_drain") is not True or row.get("adopted")!=[]
                or row.get("receipt_binary_matches") is not True
                or row.get("receipt_sources_match") is not True
                or type(row.get("assertions")) is not int or row["assertions"]!=counts[row["name"]]
                or not isinstance(row.get("receipt_sha256"),str) or not re.fullmatch(r"[a-f0-9]{64}",row["receipt_sha256"])
                or not isinstance(profiles,list) or not profiles):
            raise ValueError("incomplete operational coverage control evidence")
        if row["name"] in watch_observations:
            if row.get("observation_names")!=sorted(watch_observations[row["name"]]):
                raise ValueError("operational watcher receipt observations differ")
        elif row["name"] in PORTAL.PROCESS_COUNTS:
            PORTAL.check_summary(row["name"], row)
        elif row["name"] == CLI_ENTRYPOINTS.LABEL:
            CLI_ENTRYPOINTS.check_summary(row, CLI_ENTRYPOINTS.package_version(root))
        elif "observation_names" in row:
            raise ValueError("unexpected operational watcher observations")
        for profile in profiles:
            if (not isinstance(profile,dict) or not isinstance(profile.get("name"),str)
                    or not profile["name"].startswith(row["name"]+"-") or "/" in profile["name"]
                    or not profile["name"].endswith(".profraw")
                    or type(profile.get("bytes")) is not int or profile["bytes"]<=0
                    or not isinstance(profile.get("sha256"),str) or not re.fullmatch(r"[a-f0-9]{64}",profile["sha256"])):
                raise ValueError("invalid direct operational profile evidence")
        if len({profile["name"] for profile in profiles})!=len(profiles):
            raise ValueError("duplicate operational profile evidence")
        profile_total+=len(profiles)
    count=report.get("profile_process_files")
    if type(count) is not int or count<profile_total:
        raise ValueError("operational profile evidence exceeds the measured profile inventory")


def verify(report, revision, root=ROOT):
    if not re.fullmatch(r"[a-f0-9]{40}", revision) or report.get("commit") != revision:
        raise ValueError("coverage report does not name this exact candidate commit")
    missing = report.get("not_in_export")
    rows = report.get("per_file")
    if not isinstance(missing, list) or not isinstance(rows, dict) or not rows:
        raise ValueError("coverage inventory is missing")
    if not all(isinstance(s, str) for s in missing):
        raise ValueError("invalid missing-file inventory")
    classified = classify_missing(report, root)
    absent = classified["unclassified_production_without_counters"]
    if absent:
        raise ValueError("production Rust files without counters: " + ", ".join(absent))
    if not {"first_party_rust", "upstream_derived_kernel"}.issubset(report.get("groups", {})):
        raise ValueError("required groups are missing")
    if "strict_first_party_without_separate_test_modules" not in report:
        raise ValueError("strict first-party counters are missing")
    verify_operational_controls(report, root)
    return classified


def verify_inventory(report):
    tracked = subprocess.check_output(
        ["git","-C",ROOT,"ls-files","-z","--","crates"], text=True).split("\0")
    expected = {p for p in tracked if p.endswith(".rs")}
    present, missing = set(report["per_file"]), set(report["not_in_export"])
    if present & missing or present | missing != expected or len(missing) != len(report["not_in_export"]):
        raise ValueError("coverage inventory differs from tracked Rust files at the candidate revision")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument("--revision", required=True)
    opt = parser.parse_args()
    report = json.loads(opt.report.read_text())
    classified = verify(report, opt.revision)
    verify_inventory(report)
    print(json.dumps({"target_scope": report.get("target_scope"), "unmeasured_source": classified},
                     sort_keys=True))
    print("No classified absent source is counted as a covered line or branch.")
    # Reuse the independent evaluator; its exact integer comparisons decide the numeric gate.
    checker = Path(__file__).resolve().parents[1] / "verification/quality/check_coverage.py"
    raise SystemExit(subprocess.run(["python3", checker, opt.report], check=False).returncode)


if __name__ == "__main__":
    main()
