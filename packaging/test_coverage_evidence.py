import hashlib
import importlib.util
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ENTRY = Path(__file__).with_name("coverage_evidence.py")
spec = importlib.util.spec_from_file_location("evidence", ENTRY)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
SHA = "1" * 40
SCRIPTS = {
    "git-hooks": "verification/git_hooks28/controls.py",
    "refresh-client": "verification/refresh_client/public.py",
    "daemon-control": "verification/daemon_control29/controls.py",
    "watch-health": "verification/watch_health30/public.py",
    "watch-alias": "verification/watch_alias27/controls.py",
}
DAEMON_SUPPORT = "verification/mcp_scope/ordered.py"
COUNTS = {"git-hooks":11,"refresh-client":69,"daemon-control":14,"watch-health":7,"watch-alias":5}
WATCH_NAMES = {
    "watch-health": sorted([
        "real_daemon_subscribed_after_fenced_full",
        "unrelated_repo_and_ordinary_stdio_do_not_receive_watched_receipt",
        "publication_error_does_not_invent_backend_fault",
        "failed_publication_preserves_pinned_and_fresh_graphs",
        "real_queued_repair_and_subscription_remain_distinct",
        "repaired_graph_agrees_with_independent_full_index",
        "actual_owner_stop_after_watch_activity",
    ]),
    "watch-alias": sorted([
        "new_alias_without_inroot_notification_remains_unobserved",
        "full_fallback_sql_abort_old_and_fresh_reader_then_queued_repair",
        "unlink_restores_scoped_and_unselected_dirty_source_not_read",
        "manual_selected_scope_and_strict_full_default_preserved",
        "outside_symlink_and_linked_config_remain_refused",
    ]),
}


def candidate_input_digest(relative):
    return hashlib.sha256((ENTRY.parents[1]/relative).read_bytes()).hexdigest()


def copy_control_sources(root):
    for relative in (*SCRIPTS.values(), DAEMON_SUPPORT):
        path=root/relative
        path.parent.mkdir(parents=True,exist_ok=True)
        path.write_bytes((ENTRY.parents[1]/relative).read_bytes())


def report():
    counts = {"lines":{"total":10001,"hit":10001}, "branches":{"total":19999,"hit":19999}}
    tracked = subprocess.check_output(["git","-C",ENTRY.parents[1],"ls-files","-z","--","crates"],text=True).split("\0")
    host="x86_64-unknown-linux-gnu"
    target={"host":host,"target":host,"rustc_cfg":["unix",'target_family="unix"','target_arch="x86_64"','target_os="linux"'],
            "cargo_argv":["cargo","test","--workspace","--locked","--target",host,"--message-format=json"]}
    binary="2"*64
    rows=[{"name":name,"script":SCRIPTS[name],"script_sha256":candidate_input_digest(SCRIPTS[name]),
           "binary_sha256":binary,"passed":True,"actual_rc":0,"timed_out":False,
           "leader_identity":{"pid":11,"parent_pid":10,"start_ticks":42},
           "ownership_verified":True,"owned_drain":True,"adopted":[],"receipt_binary_matches":True,"receipt_sources_match":True,
           "tracked_input_sha256":{SCRIPTS[name]:candidate_input_digest(SCRIPTS[name]),
                                   **({DAEMON_SUPPORT:candidate_input_digest(DAEMON_SUPPORT)} if name in ("daemon-control","watch-health") else {})},
           "assertions":COUNTS[name],"receipt_sha256":"3"*64,
           **({"observation_names":WATCH_NAMES[name]} if name in WATCH_NAMES else {}),
           "profiles":[{"name":name+"-fixture.profraw","bytes":1,"sha256":"4"*64}]}
          for name in SCRIPTS]
    return {"commit":SHA,"not_in_export":[],"target_scope":target,"profile_process_files":len(SCRIPTS),
            "external_controls":{"binary_sha256":binary,"controls":rows,"all_passed":True},
            "per_file":{p:counts for p in tracked if p.endswith(".rs")},
            "groups":{"first_party_rust":counts.copy(),"upstream_derived_kernel":counts.copy()},
            "strict_first_party_without_separate_test_modules":counts.copy()}


class Evidence(unittest.TestCase):
    def run_gate(self, data, expected=SHA):
        with tempfile.TemporaryDirectory() as work:
            path=Path(work)/"coverage.json";path.write_text(json.dumps(data))
            return subprocess.run(["python3", ENTRY, path, "--revision",expected],
                                  capture_output=True, text=True)
    def test_exact_evidence_can_pass_and_one_missed_outcome_fails(self):
        data=report();self.assertEqual(self.run_gate(data).returncode,0)
        data["groups"]["first_party_rust"]["lines"]={"total":10001,"hit":10000}
        r=self.run_gate(data);self.assertNotEqual(r.returncode,0);self.assertIn("1 uncovered",r.stdout)
    def test_omissions_have_no_implicit_declaration_or_generated_file_exception(self):
        for path in ["crates/tester/build.rs","crates/something/src/lib.rs"]:
            data=report();data["not_in_export"].append(path)
            with self.assertRaisesRegex(ValueError,"without counters"):module.verify(data,SHA)
    def test_omitted_executable_source_silently_removed_from_the_manifest_fails(self):
        data=report();data["per_file"].pop("crates/cli/src/rpc.rs")
        with self.assertRaisesRegex(ValueError,"inventory differs"):module.verify_inventory(data)
    def test_declaration_only_body_must_be_identical_to_reviewed_bytes(self):
        for rel in module.DECLARATIONS:
            with self.subTest(path=rel), tempfile.TemporaryDirectory() as work:
                data=report();data["per_file"].pop(rel);data["not_in_export"]=[rel]
                root=Path(work)
                with self.assertRaisesRegex(ValueError,"without counters"):module.verify(data,SHA,root)
                entry=root/rel;entry.parent.mkdir(parents=True)
                # The exact current reviewed tracked bytes, not a synthetic empty
                # fixture or a widened exclusion. An appended body invalidates it.
                exact=(ENTRY.parents[1]/rel).read_bytes()
                entry.write_bytes(exact)
                copy_control_sources(root)
                classified=module.verify(data,SHA,root)
                self.assertEqual(classified["declarations_without_counters"],[rel])
                entry.write_bytes(exact+b"\nfn logic() { panic!() }\n")
                with self.assertRaisesRegex(ValueError,"without counters"):module.verify(data,SHA,root)

    def test_reviewed_core_module_root_does_not_exempt_implementation(self):
        declarations = "crates/core/src/lib.rs"
        implementation = "crates/core/src/verified_navigation.rs"
        data = report()
        data["per_file"].pop(declarations)
        data["not_in_export"] = [declarations]
        module.verify_inventory(data)
        self.assertEqual(module.verify(data, SHA)["declarations_without_counters"], [declarations])

        # An executable module declared by an exempt module root still needs
        # its own counters. The inventory is otherwise complete and valid.
        data["per_file"].pop(implementation)
        data["not_in_export"].append(implementation)
        module.verify_inventory(data)
        self.assertFalse(module.check_declaration(ENTRY.parents[1], implementation))
        self.assertEqual(
            module.classify_missing(data, ENTRY.parents[1])["unclassified_production_without_counters"],
            [implementation],
        )
        with self.assertRaisesRegex(ValueError, "production Rust files without counters: " + implementation):
            module.verify(data, SHA)

    def test_interface_family_implementation_requires_its_own_counters(self):
        path = "crates/core/src/interface_family.rs"
        data = report()
        data["per_file"].pop(path)
        data["not_in_export"] = [path]
        module.verify_inventory(data)
        self.assertNotIn(path, module.DECLARATIONS)
        self.assertFalse(module.check_declaration(ENTRY.parents[1], path))
        with self.assertRaisesRegex(ValueError, "production Rust files without counters: " + path):
            module.verify(data, SHA)

    def test_core_model_with_executable_method_requires_its_own_counters(self):
        path = "crates/core/src/model.rs"
        data = report()
        data["per_file"].pop(path)
        data["not_in_export"] = [path]
        module.verify_inventory(data)
        self.assertNotIn(path, module.DECLARATIONS)
        self.assertFalse(module.check_declaration(ENTRY.parents[1], path))
        with self.assertRaisesRegex(ValueError, "production Rust files without counters: " + path):
            module.verify(data, SHA)

    def test_inactive_daemon_fallback_requires_exact_unix_run_scope(self):
        rel="crates/cli/src/lifecycle/daemon_control.rs"
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);entry=root/rel;entry.parent.mkdir(parents=True)
            exact=(ENTRY.parents[1]/rel).read_bytes();entry.write_bytes(exact)
            copy_control_sources(root)
            data=report();data["per_file"].pop(rel);data["not_in_export"]=[rel]
            data.pop("target_scope")
            self.assertFalse(module.check_declaration(root,rel))
            with self.assertRaisesRegex(ValueError,"without counters"):module.verify(data,SHA,root)
            for host,(arch,os_name) in module.SUPPORTED_UNIX_TARGETS.items():
                with self.subTest(host=host):
                    scope={"host":host,"target":host,
                           "rustc_cfg":["unix",'target_family="unix"',f'target_arch="{arch}"',f'target_os="{os_name}"'],
                           "cargo_argv":["cargo","test","--workspace","--locked","--target",host,"--message-format=json"]}
                    data["target_scope"]=scope
                    classified=module.classify_missing(data,root)
                    self.assertEqual(classified["unix_inactive_fallback_without_counters"],[rel])
                    if os_name=="linux":
                        self.assertEqual(module.verify(data,SHA,root),classified)
                    else:
                        with self.assertRaisesRegex(ValueError,"Linux target"):
                            module.verify(data,SHA,root)
                    for wrong in [
                        {**scope,"target":"x86_64-pc-windows-msvc"},
                        {**scope,"rustc_cfg":[*scope["rustc_cfg"],"windows"]},
                        {**scope,"rustc_cfg":[*scope["rustc_cfg"],'target_family="windows"']},
                        {**scope,"cargo_argv":["cargo","test","--workspace","--locked"]},
                    ]:
                        data["target_scope"]=wrong
                        with self.assertRaisesRegex(ValueError,"without counters"):module.verify(data,SHA,root)
                    data["target_scope"]=scope
                    entry.write_bytes(exact+b"\nfn newly_reachable() { panic!() }\n")
                    with self.assertRaisesRegex(ValueError,"without counters"):module.verify(data,SHA,root)
                    entry.write_bytes(exact)
            data["target_scope"]={"host":"x86_64-pc-windows-msvc","target":"x86_64-pc-windows-msvc",
                                  "rustc_cfg":["windows",'target_family="windows"'],
                                  "cargo_argv":["cargo","test","--workspace","--locked","--target","x86_64-pc-windows-msvc","--message-format=json"]}
            with self.assertRaisesRegex(ValueError,"without counters"):module.verify(data,SHA,root)

    def test_operational_control_receipts_and_direct_profiles_are_required(self):
        for fault in ("missing", "gate", "timeout", "undrained", "adopted", "wrong_binary", "wrong_tracked_source", "no_profiles", "duplicate_profile"):
            with self.subTest(fault=fault):
                data=report()
                controls=data["external_controls"]
                row=controls["controls"][0]
                if fault=="missing":data.pop("external_controls")
                elif fault=="gate":controls["all_passed"]=False
                elif fault=="timeout":row["timed_out"]=True
                elif fault=="undrained":row["owned_drain"]=False
                elif fault=="adopted":row["adopted"]=[{"pid":12}]
                elif fault=="wrong_binary":row["binary_sha256"]="9"*64
                elif fault=="wrong_tracked_source":
                    # The receipt is internally consistent but not the candidate.
                    row["script_sha256"]="9"*64
                    row["tracked_input_sha256"][row["script"]]="9"*64
                elif fault=="no_profiles":row["profiles"]=[]
                else:row["profiles"].append(row["profiles"][0])
                with self.assertRaisesRegex(ValueError,"operational"):
                    module.verify(data,SHA)

    def test_watcher_operational_roster_and_receipts_are_exact(self):
        for fault in ("missing-health","missing-alias","reordered","wrong-count","old-count",
                      "same-count-wrong-name","missing-name","wrong-script","wrong-support",
                      "absent-source-match","missing-profile","foreign-profile","adopted","profile-count"):
            with self.subTest(fault=fault):
                data=report()
                rows=data["external_controls"]["controls"]
                health,alias=rows[3:]
                if fault=="missing-health":rows.pop(3)
                elif fault=="missing-alias":rows.pop(4)
                elif fault=="reordered":rows[3],rows[4]=alias,health
                elif fault=="wrong-count":health["assertions"]=6
                elif fault=="old-count":rows[0]["assertions"]=10
                elif fault=="same-count-wrong-name":health["observation_names"]=["unknown",*WATCH_NAMES["watch-health"][1:]]
                elif fault=="missing-name":alias.pop("observation_names")
                elif fault=="wrong-script":health["script"]=SCRIPTS["daemon-control"]
                elif fault=="wrong-support":health["tracked_input_sha256"][DAEMON_SUPPORT]="9"*64
                elif fault=="absent-source-match":alias.pop("receipt_sources_match")
                elif fault=="missing-profile":health["profiles"]=[]
                elif fault=="foreign-profile":alias["profiles"][0]["name"]="watch-health-fixture.profraw"
                elif fault=="adopted":alias["adopted"]=[{"pid":12}]
                else:data["profile_process_files"]=4
                with self.assertRaisesRegex(ValueError,"operational"):
                    module.verify(data,SHA)
        self.assertEqual(sum(r["assertions"] for r in report()["external_controls"]["controls"]),106)

    def test_runner_watcher_receipts_require_actual_exact_observations_and_source_fields(self):
        coverage=ENTRY.parents[1]/"verification/quality/coverage.py"
        spec=importlib.util.spec_from_file_location("coverage_watch_receipt",coverage)
        runner=importlib.util.module_from_spec(spec);spec.loader.exec_module(runner)
        self.assertEqual(list(runner.OPERATIONAL_SPECS),list(SCRIPTS))
        for label,(relative,named,timeout,field,count,support) in runner.OPERATIONAL_SPECS.items():
            self.assertEqual((relative,count),(SCRIPTS[label],COUNTS[label]))
            if label in WATCH_NAMES:
                self.assertEqual((named,timeout,field),(True,360,"observations"))
                self.assertEqual(support,(DAEMON_SUPPORT,) if label=="watch-health" else ())
                self.assertEqual(sorted(runner.WATCH_OBSERVATIONS[label]),WATCH_NAMES[label])
        binary="2"*64
        for label in WATCH_NAMES:
            source=SCRIPTS[label]
            inputs={source:candidate_input_digest(source)}
            doc={"binary_sha256":binary,"driver_sha256":inputs[source],
                 "observations":dict.fromkeys(WATCH_NAMES[label],True)}
            if label=="watch-health":
                inputs[DAEMON_SUPPORT]=candidate_input_digest(DAEMON_SUPPORT)
                doc.update(transport_sha256=inputs[DAEMON_SUPPORT],scope="synthetic receipt control only")
            good=runner.operational_receipt(label,doc,binary,inputs)
            self.assertEqual(good,{"assertions":COUNTS[label],"receipt_binary_matches":True,
                                   "receipt_sources_match":True,"observation_names":WATCH_NAMES[label]})
            for fault in ("missing","false","renamed","extra","bad-binary","bad-driver","extra-field"):
                bad=json.loads(json.dumps(doc));key=WATCH_NAMES[label][0]
                if fault=="missing":bad["observations"].pop(key)
                elif fault=="false":bad["observations"][key]=False
                elif fault=="renamed":bad["observations"]["unexpected"]=bad["observations"].pop(key)
                elif fault=="extra":bad["observations"]["unexpected"]=True
                elif fault=="bad-binary":bad["binary_sha256"]="9"*64
                elif fault=="bad-driver":bad["driver_sha256"]="9"*64
                else:bad["unexpected"]="field"
                if fault=="extra-field":
                    with self.assertRaisesRegex(ValueError,"receipt shape"):
                        runner.operational_receipt(label,bad,binary,inputs)
                    continue
                actual=runner.operational_receipt(label,bad,binary,inputs)
                self.assertFalse(actual["assertions"]==COUNTS[label] and actual["receipt_binary_matches"]
                                 and actual["receipt_sources_match"])
            if label=="watch-health":
                bad=dict(doc,transport_sha256="9"*64)
                self.assertFalse(runner.operational_receipt(label,bad,binary,inputs)["receipt_sources_match"])
        with tempfile.TemporaryDirectory() as work:
            path=Path(work)/"receipt.json"
            raw=b'{"observations":{"x":true}}'
            path.write_bytes(raw)
            self.assertEqual(runner.read_operational_receipt(path),(json.loads(raw),hashlib.sha256(raw).hexdigest()))
            path.write_bytes(b'{"observations":{"x":false,"x":true}}')
            with self.assertRaisesRegex(ValueError,"duplicate operational receipt"):
                runner.read_operational_receipt(path)
            path.write_bytes(b" "*65537)
            with self.assertRaisesRegex(ValueError,"oversized operational receipt"):
                runner.read_operational_receipt(path)
            path.write_bytes(raw)
            alias=path.with_name("alias.json")
            alias.symlink_to(path)
            with self.assertRaisesRegex(ValueError,"unsafe"):
                runner.read_operational_receipt(alias)
            alias.unlink()
            os.link(path,alias)
            with self.assertRaisesRegex(ValueError,"unsafe"):
                runner.read_operational_receipt(path)

    def test_runner_registers_both_watch_controls_and_refuses_unqualified_profiles(self):
        # Synthetic transport receipts exercise only runner wiring. No CLI,
        # watcher, LLVM executable or actual coverage result is represented.
        coverage=ENTRY.parents[1]/"verification/quality/coverage.py"
        spec=importlib.util.spec_from_file_location("coverage_watch_wiring",coverage)
        runner=importlib.util.module_from_spec(spec);spec.loader.exec_module(runner)
        root=ENTRY.parents[1]
        for fault in ("none","missing-health-profile","alias-adoption","wrong-health-support","stale-health-profile"):
            with self.subTest(fault=fault), tempfile.TemporaryDirectory() as work:
                work=Path(work);profiles=work/"profiles";profiles.mkdir()
                binary=work/"ordinary-cli";binary.write_bytes(b"synthetic executable identity only")
                sha=hashlib.sha256(binary.read_bytes()).hexdigest()
                seen=[]
                if fault=="stale-health-profile":
                    (profiles/"watch-health-stale.profraw").write_bytes(b"synthetic stale")
                def pretend(argv,cwd,env,stdout,stderr,timeout):
                    relative=str(Path(argv[2]).relative_to(root))
                    label=next(name for name,script in SCRIPTS.items() if relative==script)
                    seen.append(label)
                    self.assertEqual(cwd,root)
                    self.assertEqual(env["LLVM_PROFILE_FILE"],str(profiles/(label+"-%m-%p.profraw")))
                    receipt=Path(argv[-1])
                    if label=="refresh-client":
                        self.assertEqual(argv[3:],[str(binary),str(receipt)])
                        observations=["synthetic-"+str(i) for i in range(COUNTS[label])]
                        doc={"binary_sha256":sha,"runner_sha256":candidate_input_digest(relative),"checks":observations}
                    else:
                        self.assertEqual(argv[3:],["--cli",str(binary),"--out",str(receipt)])
                        observations=WATCH_NAMES.get(label,["synthetic-"+str(i) for i in range(COUNTS[label])])
                        doc={"binary_sha256":sha,"driver_sha256":candidate_input_digest(relative),
                             "observations":dict.fromkeys(observations,True)}
                        if label in ("daemon-control","watch-health"):
                            doc["transport_sha256"]=candidate_input_digest(DAEMON_SUPPORT)
                        if label=="watch-health":
                            doc["scope"]="synthetic wiring test"
                            if fault=="wrong-health-support":doc["transport_sha256"]="9"*64
                    receipt.write_text(json.dumps(doc))
                    if not (label=="watch-health" and fault=="missing-health-profile"):
                        (profiles/(label+"-123_0-456.profraw")).write_bytes(b"synthetic profile fixture only")
                    return {"actual_rc":0,"timed_out":False,"ownership_verified":True,
                            "owned_drain":True,"adopted":[{"pid":12}] if fault=="alias-adoption" and label=="watch-alias" else []}
                with (patch.object(runner,"enter_subreaper"),patch.object(runner,"require_childless"),
                      patch.object(runner,"ordinary_cli",return_value=binary),
                      patch.object(runner,"tracked_digest",side_effect=lambda r,p:candidate_input_digest(p)),
                      patch.object(runner,"bounded_control",side_effect=pretend)):
                    result=runner.operational_controls(root,work)
                self.assertEqual(result["all_passed"],fault=="none")
                self.assertEqual(seen,list(SCRIPTS)[:3] if fault=="stale-health-profile" else list(SCRIPTS))
                rows={row["name"]:row for row in result["controls"]}
                self.assertEqual(sum(rows[name]["assertions"] for name in list(SCRIPTS)[:3]),94)
                self.assertEqual(set(rows["watch-health"]["tracked_input_sha256"]),
                                 {SCRIPTS["watch-health"],DAEMON_SUPPORT})
                if fault=="stale-health-profile":
                    self.assertFalse(rows["watch-health"]["passed"])
                    self.assertNotIn("watch-alias",rows)
                else:
                    self.assertEqual(rows["watch-health"]["passed"],fault not in ("missing-health-profile","wrong-health-support"))
                    self.assertEqual(rows["watch-alias"]["passed"],fault!="alias-adoption")

    def test_operational_source_hashes_and_linux_scope_are_not_optional(self):
        data=report()
        self.assertEqual(module.verify(data,SHA)["unclassified_production_without_counters"],[])
        data["external_controls"]["controls"][2]["tracked_input_sha256"][DAEMON_SUPPORT]="9"*64
        with self.assertRaisesRegex(ValueError,"differs from candidate"):
            module.verify(data,SHA)
        data=report()
        with tempfile.TemporaryDirectory() as work:
            root=Path(work)
            copy_control_sources(root)
            self.assertEqual(module.verify(data,SHA,root)["unclassified_production_without_counters"],[])
            (root/SCRIPTS["refresh-client"]).write_bytes(b"changed source")
            with self.assertRaisesRegex(ValueError,"differs from candidate"):
                module.verify(data,SHA,root)
        data=report()
        host="aarch64-apple-darwin"
        data["target_scope"]={"host":host,"target":host,
            "rustc_cfg":["unix",'target_family="unix"','target_arch="aarch64"','target_os="macos"'],
            "cargo_argv":["cargo","test","--workspace","--locked","--target",host,"--message-format=json"]}
        with self.assertRaisesRegex(ValueError,"Linux target"):
            module.verify(data,SHA)

    @unittest.skipUnless(sys.platform.startswith("linux") and hasattr(os,"pidfd_open")
                         and hasattr(signal,"pidfd_send_signal"), "requires Linux pidfds")
    def test_operational_subreaper_rejects_separate_group_child(self):
        # Keep subreaper state confined to the helper process. The grandchild's
        # own short sleep is also a finite fallback if the tested guard fails.
        coverage=ENTRY.parents[1]/"verification/quality/coverage.py"
        with tempfile.TemporaryDirectory() as work:
            helper="""
import importlib.util,json,os,sys
from pathlib import Path
spec=importlib.util.spec_from_file_location('coverage_test',sys.argv[1])
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
root=Path(sys.argv[2])
m.enter_subreaper()
plain=m.bounded_control([sys.executable,'-c','pass'],root,os.environ.copy(),
                        root/'plain.out',root/'plain.err',2)
spawn='import subprocess,sys;subprocess.Popen([sys.executable,"-c","import time;time.sleep(3)"],start_new_session=True)'
adopted=m.bounded_control([sys.executable,'-c',spawn],root,os.environ.copy(),
                          root/'adopted.out',root/'adopted.err',2)
timed=m.bounded_control([sys.executable,'-c','import time;time.sleep(3)'],root,os.environ.copy(),
                        root/'timed.out',root/'timed.err',.25)
m.require_childless()
print(json.dumps([plain,adopted,timed]))
"""
            result=subprocess.run([sys.executable,"-B","-c",helper,str(coverage),work],
                                  capture_output=True,text=True,timeout=25)
            self.assertEqual(result.returncode,0,result.stderr)
            plain,adopted,timed=json.loads(result.stdout)
            self.assertTrue(plain["owned_drain"] and plain["ownership_verified"])
            self.assertEqual(plain["adopted"],[])
            self.assertEqual(plain["actual_rc"],0)
            self.assertTrue(adopted["owned_drain"] and adopted["ownership_verified"])
            self.assertEqual(adopted["actual_rc"],0)
            self.assertEqual(len(adopted["adopted"]),1)
            # A finite adopted child may exit naturally before enumeration.
            # Either outcome is a proven drain, never a qualified control:
            # the evidence gate independently rejects every nonempty roster.
            adopted_row=adopted["adopted"][0]
            self.assertIn(adopted_row["exit_code"],(0,-9))
            if adopted_row["exit_code"]==-9:
                self.assertTrue(adopted_row.get("signal_sent"))
            self.assertTrue(timed["timed_out"] and timed["owned_drain"])
            self.assertEqual(timed["actual_rc"],-9)
            self.assertEqual(timed["adopted"],[])

    def test_operational_control_input_must_match_tracked_blob(self):
        coverage=ENTRY.parents[1]/"verification/quality/coverage.py"
        spec=importlib.util.spec_from_file_location("coverage_tracked",coverage)
        runner=importlib.util.module_from_spec(spec);spec.loader.exec_module(runner)
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);script=root/"control.py";script.write_bytes(b"tracked")
            with patch.object(runner.subprocess,"check_output",return_value=b"tracked"):
                self.assertEqual(runner.tracked_digest(root,"control.py"),runner.digest(script))
                script.write_bytes(b"changed")
                with self.assertRaisesRegex(RuntimeError,"differs from tracked"):
                    runner.tracked_digest(root,"control.py")

    def test_adaptive_controls_are_separate_test_only_not_removed_from_inventory(self):
        root=ENTRY.parents[1]
        spec=importlib.util.spec_from_file_location("coverage_grouping",root/"verification/quality/coverage.py")
        runner=importlib.util.module_from_spec(spec);spec.loader.exec_module(runner)
        qa="crates/core/src/query/adaptive_controls.rs"
        production="crates/core/src/adaptive_context.rs"
        adjacent="crates/core/src/query.rs"
        decoy="crates/core/src/query/adaptive_controls_helpers.rs"
        self.assertIn("#[cfg(test)]\nmod adaptive_controls;",(root/adjacent).read_text())
        self.assertTrue((root/qa).is_file())
        files={production:{"lines":{"hit":35,"total":266}},
               adjacent:{"lines":{"hit":1,"total":3}},
               qa:{"lines":{"hit":100,"total":100}},
               decoy:{"lines":{"hit":0,"total":1}}}
        strict,separate=runner.split_first_party(files)
        self.assertEqual(set(strict),{production,adjacent,decoy})
        self.assertEqual(separate,{qa:files[qa]})
        self.assertEqual({**strict,**separate},files)
        self.assertEqual(sum(f["lines"]["total"] for f in strict.values()),270)
        self.assertEqual(sum(f["lines"]["total"] for f in files.values()),370)

    def test_navigation_flow_controls_are_separate_test_only_not_removed_from_inventory(self):
        root=ENTRY.parents[1]
        spec=importlib.util.spec_from_file_location("coverage_flow_grouping",root/"verification/quality/coverage.py")
        runner=importlib.util.module_from_spec(spec);spec.loader.exec_module(runner)
        qa="crates/cli/src/navigation_markdown/flow_controls.rs"
        production="crates/cli/src/navigation_markdown.rs"
        decoy="crates/cli/src/navigation_markdown/flow_controls_helpers.rs"
        self.assertIn("#[cfg(test)]\nmod flow_controls;",(root/production).read_text())
        self.assertTrue((root/qa).is_file())
        files={production:{"lines":{"hit":1547,"total":1718}},
               qa:{"lines":{"hit":100,"total":100}},
               decoy:{"lines":{"hit":0,"total":1}}}
        strict,separate=runner.split_first_party(files)
        self.assertEqual(set(strict),{production,decoy})
        self.assertEqual(separate,{qa:files[qa]})
        self.assertEqual({**strict,**separate},files)
        self.assertEqual(sum(f["lines"]["total"] for f in strict.values()),1719)
        self.assertEqual(sum(f["lines"]["total"] for f in files.values()),1819)

    def test_artifact_inventory_missing_workspace_object_fails_closed(self):
        coverage=ENTRY.parents[1]/"verification/quality/coverage.py"
        spec=importlib.util.spec_from_file_location("coverage_inventory",coverage)
        runner=importlib.util.module_from_spec(spec);spec.loader.exec_module(runner)
        with tempfile.TemporaryDirectory() as work:
            root=Path(work).resolve();crate=root/"crates"/"cli";crate.mkdir(parents=True)
            exe=root/"test";exe.write_bytes(b"fixture")
            log=root/"build.jsonl"
            row={"reason":"compiler-artifact","manifest_path":str(crate/"Cargo.toml"),
                 "target":{"kind":["bin"]},"executable":str(exe)}
            log.write_text(json.dumps(row)+"\n")
            self.assertEqual(runner.workspace_artifacts(root,log),[str(exe)])
            exe.unlink()
            with self.assertRaisesRegex(RuntimeError,"missing workspace executable"):
                runner.workspace_artifacts(root,log)

            # The operational controls must select the actual ordinary CLI,
            # never a test harness or another same-named executable.
            exe.write_bytes(b"fixture")
            row["target"]={"kind":["bin"],"name":"codeweave","src_path":str(crate/"src/bin/codeweave.rs")}
            row["profile"]={"test":False}
            log.write_text(json.dumps(row)+"\n")
            self.assertEqual(runner.ordinary_cli(root,log),exe)
            row["profile"]["test"]=True
            log.write_text(json.dumps(row)+"\n")
            with self.assertRaisesRegex(RuntimeError,"unique ordinary instrumented"):
                runner.ordinary_cli(root,log)
    def test_stale_missing_or_absent_input_never_passes(self):
        with self.assertRaises(ValueError):module.verify(report(), "2"*40)
        for key in ["commit","not_in_export","per_file","groups","strict_first_party_without_separate_test_modules"]:
            data=report();del data[key]
            self.assertNotEqual(self.run_gate(data).returncode,0,key)
    def test_actual_incomplete_workspace_snapshot_cannot_promote(self):
        root=ENTRY.parents[1]
        path=root/"verification/quality/b9ab135/coverage-workspace-and-external.json"
        data=json.loads(path.read_text())
        self.assertNotEqual(self.run_gate(data,data["commit"]).returncode,0)

if __name__=="__main__":unittest.main()
