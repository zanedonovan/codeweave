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
    "portal-navigation": "verification/portal_navigation/public.py",
    "symbol-uses": "verification/symbol_uses/public.py",
    "cli-entrypoints": "verification/cli_entrypoints/public.py",
}
DAEMON_SUPPORT = "verification/mcp_scope/ordered.py"
PORTAL_SUPPORT = "verification/quality/public_mcp.py"
PORTAL = module.PORTAL
CLI_ENTRYPOINTS = module.CLI_ENTRYPOINTS
COUNTS = {"git-hooks":11,"refresh-client":69,"daemon-control":14,"watch-health":7,"watch-alias":5,"portal-navigation":83,"symbol-uses":40,"cli-entrypoints":50}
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
    for relative in (*SCRIPTS.values(), DAEMON_SUPPORT, PORTAL_SUPPORT, *CLI_ENTRYPOINTS.SUPPORT):
        path=root/relative
        path.parent.mkdir(parents=True,exist_ok=True)
        path.write_bytes((ENTRY.parents[1]/relative).read_bytes())


def synthetic_portal_doc(label, binary):
    # This fixture is solely a parser/wiring adversary; it is not operational evidence.
    processes = []
    pid = 100
    for role, count in PORTAL.PROCESS_COUNTS[label].items():
        for i in range(count):
            rc = int(role == 'cli' and i < PORTAL.REFUSALS[label])
            processes.append({'pid':pid,'role':role,'rc':rc})
            pid += 1
    driver = SCRIPTS[label]
    inputs = {driver:candidate_input_digest(driver), PORTAL_SUPPORT:candidate_input_digest(PORTAL_SUPPORT)}
    if label == 'portal-navigation':
        labels = set(PORTAL.PORTAL_NAMES)
        witness = {}
        for repo in ('saved','metadata'):
            revision = 'cg1-ast:synthetic'
            ident = 'function:'+'1'*32
            graph = {'repo':repo,'revision':revision,'revisions':{repo:revision},'groups':[
                {'root':{'name':'dispatchItem','filePath':'first.ts','id':ident}},
                {'root':{'name':'dispatchItem','filePath':'deps/second.ts','id':'function:'+'2'*32}},
            ]}
            witness[repo] = {'graph':graph,'hint':{},'wideGroups':24,'revision':revision}
            labels.add(f'{repo}: expand {ident} revision secure JSON headers')
        doc = dict(binary_sha256=binary,harness_sha256={
            driver.removeprefix('verification/'):inputs[driver],
            PORTAL_SUPPORT.removeprefix('verification/'):inputs[PORTAL_SUPPORT]},
            fixture_sha256=dict(PORTAL.PORTAL_INITIAL), fixture_sha256_after=dict(PORTAL.PORTAL_FINAL),
            foreign_fixture_sha256=dict(PORTAL.PORTAL_FOREIGN),processes=processes,
            checks=dict.fromkeys(labels,True),witness=witness,
            scope='Actual same-archive scoped CLI, HTTP and MCP navigation observations. Not fake collector API or upstream GUI parity.')
    else:
        response=dict(revision='cg1-ast:synthetic',totalFiles=0,totalOccurrences=0,
                      sourceUnavailable=False,truncated=False)
        doc=dict(binary_sha256=binary,verifier_sha256=inputs[driver],client_sha256=inputs[PORTAL_SUPPORT],
            fixture_sha256=dict(PORTAL.USES_INITIAL),fixture_sha256_after=dict(PORTAL.USES_FINAL),
            processes=processes,runtime='actual local CLI, loopback HTTP, default stdio inventory; not browser UI',
            checks=dict.fromkeys(PORTAL.USES_NAMES,True),responses={k:dict(response) for k in PORTAL.USES_RESPONSE_NAMES},
            **{'pass':True})
    return doc, inputs


def synthetic_portal_summary(label, binary):
    doc,inputs=synthetic_portal_doc(label,binary)
    result=PORTAL.validate(label,doc,binary,inputs,SCRIPTS[label],PORTAL_SUPPORT)
    profiles=[{"name":f"{label}-123_0-{row['pid']}.profraw","bytes":1,"sha256":"4"*64}
              for row in doc['processes']]
    return dict(result,tracked_input_sha256=inputs,profiles=profiles,exact_profile_process_roster=True)


def synthetic_entrypoint_doc(binary):
    # Synthetic validation adversary only; never operational or LLVM evidence.
    cli=CLI_ENTRYPOINTS
    sources={p:candidate_input_digest(p) for p in (cli.DRIVER,*cli.SUPPORT)}
    processes=[dict(index=i,pid=200+i,start_ticks=43+i,parent_pid=11,role=role,rc=rc,
                    owned_drain=True,adopted=[],stdin_eof=True,stdout_eof=True,
                    request_ids=list(cli.REQUEST_IDS) if role=='mcp' else [],
                    reply_ids=list(cli.REPLY_IDS) if role=='mcp' else [])
               for i,(role,rc) in enumerate(cli.ROSTER)]
    doc=dict(binary_sha256=binary,package_version=cli.package_version(ENTRY.parents[1]),
             harness_sha256={cli.DRIVER.removeprefix('verification/'):sources[cli.DRIVER],
                 cli.SUPPORT[0].removeprefix('verification/'):sources[cli.SUPPORT[0]]},
             coverage_harness_sha256=sources,fixture_sha256=cli.FIXTURES,
             fixture_sha256_after=cli.FIXTURES,processes=processes,
             checks=dict.fromkeys(cli.CHECKS,True),scope=cli.SCOPE)
    return doc,sources


def synthetic_entrypoint_summary(binary):
    doc,sources=synthetic_entrypoint_doc(binary)
    result=CLI_ENTRYPOINTS.validate(doc,binary,sources)
    profiles=[{"name":f"cli-entrypoints-123_0-{row['pid']}.profraw","bytes":1,"sha256":"4"*64}
              for row in doc['processes']]
    return dict(result,tracked_input_sha256=sources,profiles=profiles,exact_profile_process_roster=True)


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
    for row in rows:
        if row["name"] in PORTAL.PROCESS_COUNTS:row.update(synthetic_portal_summary(row["name"],binary))
        if row["name"] == CLI_ENTRYPOINTS.LABEL:row.update(synthetic_entrypoint_summary(binary))
    return {"commit":SHA,"not_in_export":[],"target_scope":target,"profile_process_files":sum(len(r["profiles"]) for r in rows),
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
                health,alias=rows[3:5]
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
        self.assertEqual(sum(r["assertions"] for r in report()["external_controls"]["controls"][:5]),106)
        self.assertEqual(sum(r["assertions"] for r in report()["external_controls"]["controls"][:7]),229)
        self.assertEqual(sum(r["assertions"] for r in report()["external_controls"]["controls"]),279)

    def test_runner_watcher_receipts_require_actual_exact_observations_and_source_fields(self):
        coverage=ENTRY.parents[1]/"verification/quality/coverage.py"
        spec=importlib.util.spec_from_file_location("coverage_watch_receipt",coverage)
        runner=importlib.util.module_from_spec(spec);spec.loader.exec_module(runner)
        self.assertEqual(list(runner.OPERATIONAL_SPECS),list(SCRIPTS))
        for label,(relative,named,timeout,field,count,support) in runner.OPERATIONAL_SPECS.items():
            self.assertEqual((relative,count),(SCRIPTS[label],COUNTS[label]))
            if label in PORTAL.PROCESS_COUNTS:
                self.assertEqual((named,timeout,field,support),(False,600,"checks",(PORTAL_SUPPORT,)))
            if label == CLI_ENTRYPOINTS.LABEL:
                self.assertEqual((named,timeout,field,support),(False,600,"checks",CLI_ENTRYPOINTS.SUPPORT))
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
        for fault in ("none","missing-health-profile","alias-adoption","wrong-health-support","stale-health-profile",
                      "missing-portal-profile","foreign-portal-profile","wrong-portal-fixture","portal-adoption",
                      "missing-entrypoint-profile","foreign-entrypoint-profile","duplicate-entrypoint-profile",
                      "wrong-entrypoint-rc","wrong-entrypoint-fixture","wrong-entrypoint-name"):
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
                    receipt=Path(argv[-2] if label==CLI_ENTRYPOINTS.LABEL else argv[-1])
                    if label=="refresh-client":
                        self.assertEqual(argv[3:],[str(binary),str(receipt)])
                        observations=["synthetic-"+str(i) for i in range(COUNTS[label])]
                        doc={"binary_sha256":sha,"runner_sha256":candidate_input_digest(relative),"checks":observations}
                    elif label in PORTAL.PROCESS_COUNTS:
                        self.assertEqual(argv[3:],[str(binary),str(receipt)])
                        doc,_=synthetic_portal_doc(label,sha)
                        if fault=='wrong-portal-fixture' and label=='portal-navigation':doc['fixture_sha256_after'].clear()
                    elif label==CLI_ENTRYPOINTS.LABEL:
                        self.assertEqual(argv[3:],[str(binary),str(receipt),'--owned'])
                        doc,_=synthetic_entrypoint_doc(sha)
                        if fault=='wrong-entrypoint-rc':doc['processes'][5]['rc']=1
                        if fault=='wrong-entrypoint-fixture':doc['fixture_sha256_after']={}
                        if fault=='wrong-entrypoint-name':
                            doc['checks']['renamed']=doc['checks'].pop(CLI_ENTRYPOINTS.CHECKS[0])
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
                    if label in PORTAL.PROCESS_COUNTS:
                        for i,process in enumerate(doc['processes']):
                            if label=='portal-navigation' and fault=='missing-portal-profile' and i==0:continue
                            pid=99999 if label=='portal-navigation' and fault=='foreign-portal-profile' and i==0 else process['pid']
                            (profiles/f"{label}-123_0-{pid}.profraw").write_bytes(b"synthetic profile fixture only")
                    elif label==CLI_ENTRYPOINTS.LABEL:
                        for i,process in enumerate(doc['processes']):
                            if fault=='missing-entrypoint-profile' and i==0:continue
                            pid=99999 if fault=='foreign-entrypoint-profile' and i==0 else process['pid']
                            (profiles/f"{label}-123_0-{pid}.profraw").write_bytes(b"synthetic profile fixture only")
                        if fault=='duplicate-entrypoint-profile':
                            (profiles/f"{label}-124_0-{doc['processes'][0]['pid']}.profraw").write_bytes(b"synthetic duplicate PID")
                    elif not (label=="watch-health" and fault=="missing-health-profile"):
                        (profiles/(label+"-123_0-456.profraw")).write_bytes(b"synthetic profile fixture only")
                    return {"actual_rc":0,"timed_out":False,"ownership_verified":True,
                            "leader_identity":{"pid":11,"parent_pid":10,"start_ticks":42},
                            "owned_drain":True,"adopted":[{"pid":12}] if (fault=="alias-adoption" and label=="watch-alias"
                                or fault=="portal-adoption" and label=="portal-navigation") else []}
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
                    self.assertEqual(rows["portal-navigation"]["passed"],fault not in (
                        "missing-portal-profile","foreign-portal-profile","wrong-portal-fixture","portal-adoption"))
                    self.assertTrue(rows["symbol-uses"]["passed"])
                    self.assertEqual(rows["cli-entrypoints"]["passed"],not fault.endswith("entrypoint-profile") and fault not in ("wrong-entrypoint-rc","wrong-entrypoint-fixture","wrong-entrypoint-name"))


    def test_portal_raw_receipts_require_exact_named_fixture_and_process_rosters(self):
        for label in PORTAL.PROCESS_COUNTS:
            doc, inputs = synthetic_portal_doc(label, "2"*64)
            good = PORTAL.validate(label,doc,"2"*64,inputs,SCRIPTS[label],PORTAL_SUPPORT)
            self.assertEqual(good['assertions'],COUNTS[label])
            self.assertEqual(len(good['direct_processes']),sum(PORTAL.PROCESS_COUNTS[label].values()))
            for fault in ('missing-check','false','relabeled','fixture-before','fixture-after','wrong-binary',
                          'wrong-helper','foreign-pid','missing-process','bad-http-exit','wrong-role',
                          'wrong-refusal','wrong-refusal-code','extra-field','wrong-specific'):
                with self.subTest(label=label,fault=fault):
                    bad=json.loads(json.dumps(doc));key=next(iter(bad['checks']))
                    if fault=='missing-check':bad['checks'].pop(key)
                    elif fault=='false':bad['checks'][key]=False
                    elif fault=='relabeled':bad['checks']['foreign assertion']=bad['checks'].pop(key)
                    elif fault=='fixture-before':bad['fixture_sha256'][next(iter(bad['fixture_sha256']))]='0'*64
                    elif fault=='fixture-after':bad['fixture_sha256_after'].pop(next(iter(bad['fixture_sha256_after'])))
                    elif fault=='wrong-binary':bad['binary_sha256']='0'*64
                    elif fault=='wrong-helper':
                        if label=='portal-navigation':bad['harness_sha256']['quality/public_mcp.py']='0'*64
                        else:bad['client_sha256']='0'*64
                    elif fault=='foreign-pid':bad['processes'][1]['pid']=bad['processes'][0]['pid']
                    elif fault=='missing-process':bad['processes'].pop()
                    elif fault=='bad-http-exit':next(r for r in bad['processes'] if r['role']=='http')['rc']=1
                    elif fault=='wrong-role':bad['processes'][0]['role']='mcp'
                    elif fault=='wrong-refusal':bad['processes'][0]['rc']=1-bad['processes'][0]['rc']
                    elif fault=='wrong-refusal-code':
                        next((r for r in bad['processes'] if r['role']=='cli' and r['rc']==1), bad['processes'][0])['rc']=2
                    elif fault=='extra-field':bad['foreign']='unexpected'
                    elif label=='portal-navigation':bad['witness']['saved']['graph']['groups'][0]['root']['id']='not-an-id'
                    else:bad['responses'].pop(next(iter(bad['responses'])))
                    with self.assertRaises(ValueError):
                        PORTAL.validate(label,bad,"2"*64,inputs,SCRIPTS[label],PORTAL_SUPPORT)

    def test_portal_packaging_recomputes_names_and_exact_direct_profile_roster(self):
        for label in PORTAL.PROCESS_COUNTS:
            for fault in ('missing','foreign','duplicate','wrong-name','short','unqualified','wrong-pid',
                          'wrong-rc','wrong-refusal-code','wrong-role','leader-pid','fixture','wrong-source','specific'):
                with self.subTest(label=label,fault=fault):
                    data=report()
                    row=next(r for r in data['external_controls']['controls'] if r['name']==label)
                    if fault=='missing':row['profiles'].pop()
                    elif fault=='foreign':row['profiles'][0]['name']=f'{label}-123_0-99999.profraw'
                    elif fault=='duplicate':row['profiles'][1]=dict(row['profiles'][0])
                    elif fault=='wrong-name':row['observation_names'][0]='not actually checked'
                    elif fault=='short':row['assertions']-=1
                    elif fault=='unqualified':row.pop('exact_profile_process_roster')
                    elif fault=='wrong-pid':row['direct_processes'][0]['pid']=row['direct_processes'][1]['pid']
                    elif fault=='wrong-rc':next(r for r in row['direct_processes'] if r['role']=='http')['rc']=1
                    elif fault=='wrong-refusal-code':
                        next((r for r in row['direct_processes'] if r['role']=='cli' and r['rc']==1), row['direct_processes'][0])['rc']=2
                    elif fault=='wrong-role':row['direct_processes'][0]['role']='mcp'
                    elif fault=='leader-pid':
                        row['direct_processes'][0]['pid']=row['leader_identity']['pid']
                        row['profiles'][0]['name']=f"{label}-123_0-{row['leader_identity']['pid']}.profraw"
                    elif fault=='fixture':row['fixture_sha256_after'].clear()
                    elif fault=='wrong-source':row['tracked_input_sha256'][PORTAL_SUPPORT]='0'*64
                    elif label=='portal-navigation':row['portal_expansion_ids']['saved']='function:'+'3'*32
                    else:row['foreign_fixture_sha256']={}
                    with self.assertRaisesRegex(ValueError,'operational'):
                        module.verify(data,SHA)

    def test_entrypoint_raw_receipt_preserves_exact_observed_names_and_processes(self):
        cli=CLI_ENTRYPOINTS
        doc,sources=synthetic_entrypoint_doc("2"*64)
        good=cli.validate(doc,"2"*64,sources)
        self.assertEqual(good['assertions'],50)
        self.assertEqual(len(good['direct_processes']),41)
        self.assertEqual([r['rc'] for r in good['direct_processes'][:38]].count(0),27)
        self.assertEqual([r['rc'] for r in good['direct_processes'][:38]].count(1),9)
        self.assertEqual([r['rc'] for r in good['direct_processes'][:38]].count(2),2)
        for fault in ('missing-name','false','relabeled','reordered','fixture','source','foreign-binary',
                      'duplicate-pid','wrong-owner','wrong-role','wrong-rc','swapped-rc','wrong-index',
                      'undrained','adoption','missing-stdin-eof','missing-stdout-eof','wrong-frame','missing-process'):
            with self.subTest(fault=fault):
                bad=json.loads(json.dumps(doc));rows=bad['processes'];key=cli.CHECKS[0]
                if fault=='missing-name':bad['checks'].pop(key)
                elif fault=='false':bad['checks'][key]=False
                elif fault=='relabeled':bad['checks']['foreign']=bad['checks'].pop(key)
                elif fault=='reordered':bad['checks'][key]=bad['checks'].pop(key)
                elif fault=='fixture':bad['fixture_sha256_after']['project/a.ts']['sha256']='0'*64
                elif fault=='source':bad['coverage_harness_sha256']['crates/cli/Cargo.toml']='0'*64
                elif fault=='foreign-binary':bad['binary_sha256']='0'*64
                elif fault=='duplicate-pid':rows[1]['pid']=rows[0]['pid']
                elif fault=='wrong-owner':rows[1]['parent_pid']=99
                elif fault=='wrong-role':rows[0]['role']='mcp'
                elif fault=='wrong-rc':rows[5]['rc']=1
                elif fault=='swapped-rc':rows[5]['rc'],rows[8]['rc']=rows[8]['rc'],rows[5]['rc']
                elif fault=='wrong-index':rows[1]['index']=0
                elif fault=='undrained':rows[0]['owned_drain']=False
                elif fault=='adoption':rows[0]['adopted']=[{'pid':99}]
                elif fault=='missing-stdin-eof':rows[-1]['stdin_eof']=False
                elif fault=='missing-stdout-eof':rows[-1]['stdout_eof']=False
                elif fault=='wrong-frame':rows[-1]['reply_ids']=[11,12,13,14,16]
                else:rows.pop()
                with self.assertRaisesRegex(ValueError,'operational cli-entrypoints'):
                    cli.validate(bad,"2"*64,sources)

    def test_entrypoint_packaging_recomputes_fresh_direct_profile_and_version(self):
        for fault in ('missing','foreign','duplicate','duplicate-pid-profile','wrong-rc','wrong-role',
                      'wrong-parent','wrong-name','wrong-fixture','wrong-version','wrong-source','absent-exact'):
            with self.subTest(fault=fault):
                data=report();row=data['external_controls']['controls'][-1]
                if fault=='missing':row['profiles'].pop()
                elif fault=='foreign':row['profiles'][0]['name']='cli-entrypoints-123_0-99999.profraw'
                elif fault=='duplicate':row['profiles'][1]=dict(row['profiles'][0])
                elif fault=='duplicate-pid-profile':row['profiles'][1]['name']='cli-entrypoints-124_0-200.profraw'
                elif fault=='wrong-rc':row['direct_processes'][5]['rc']=1
                elif fault=='wrong-role':row['direct_processes'][-1]['role']='cli'
                elif fault=='wrong-parent':
                    for process in row['direct_processes']:process['parent_pid']=99
                elif fault=='wrong-name':row['observation_names'][0]='unknown'
                elif fault=='wrong-fixture':row['fixture_sha256_after']={}
                elif fault=='wrong-version':row['package_version']='9.9.9'
                elif fault=='wrong-source':row['tracked_input_sha256']['crates/cli/Cargo.toml']='0'*64
                else:row.pop('exact_profile_process_roster')
                with self.assertRaisesRegex(ValueError,'operational'):
                    module.verify(data,SHA)

    def test_portal_fixture_hashes_are_held_and_graceful_stop_is_direct(self):
        helper=ENTRY.parents[1]/PORTAL_SUPPORT
        spec=importlib.util.spec_from_file_location('public_portal_transport',helper)
        transport=importlib.util.module_from_spec(spec);spec.loader.exec_module(transport)
        with tempfile.TemporaryDirectory() as work:
            root=Path(work).resolve();(root/'nested').mkdir();leaf=root/'nested'/'file'
            leaf.write_bytes(b'fixture')
            self.assertEqual(transport.fixture_inventory(root),{'nested/file':hashlib.sha256(b'fixture').hexdigest()})
            alias=root/'alias';alias.symlink_to(leaf)
            with self.assertRaisesRegex(ValueError,'unsafe portal fixture'):
                transport.fixture_inventory(root)
            alias.unlink();os.link(leaf,alias)
            with self.assertRaisesRegex(ValueError,'unsafe portal fixture'):
                transport.fixture_inventory(root)
            alias.unlink();alias.symlink_to(root/'nested',target_is_directory=True)
            with self.assertRaisesRegex(ValueError,'unsafe portal fixture'):
                transport.fixture_inventory(root)
            alias.unlink()
            saved=leaf.with_name('saved')
            original_open=transport.os.open
            def race(name,*args,**kwargs):
                if name=='file' and kwargs.get('dir_fd') is not None:
                    leaf.rename(saved);leaf.write_bytes(b'replaced')
                return original_open(name,*args,**kwargs)
            with patch.object(transport.os,'open',side_effect=race), self.assertRaisesRegex(ValueError,'changed before hashing'):
                transport.fixture_inventory(root)
            leaf.unlink();saved.rename(leaf)
        # Actual harmless direct child, not a process-group fixture. Its
        # Ctrl-C handler exits naturally, allowing profile flush on real CLI.
        for code in (0,7):
            script=("import signal,time,sys; signal.signal(signal.SIGINT, lambda *_:sys.exit("
                    +str(code)+")); print('ready',flush=True); time.sleep(20)")
            with subprocess.Popen([sys.executable,'-c',script],stdout=subprocess.PIPE,text=True) as child:
                self.assertEqual(child.stdout.readline(),'ready\n')
                if code==0:transport.stop_http(child)
                else:
                    with self.assertRaisesRegex(ValueError,'did not shut down successfully'):
                        transport.stop_http(child)
                self.assertEqual(child.returncode,code)
        with subprocess.Popen([sys.executable,'-c','pass']) as child:
            self.assertEqual(child.wait(timeout=5),0)
            with self.assertRaisesRegex(ValueError,'exited before graceful stop'):
                transport.stop_http(child)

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
