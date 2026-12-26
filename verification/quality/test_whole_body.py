"""Known source evidence, with explicitly altered counterfactual reports only for fail-closed tests."""
import copy,io,json,tarfile,tempfile,unittest
from pathlib import Path
import whole_body as Q
import body_controls as C

E=Q.HERE/"body-gate"
class Complete(unittest.TestCase):
    def setUp(self):
        old=Q.HERE/"8407636"
        self.r={k:Q.read(old/(k+".json")) for k in Q.COUNTS}
        self.ex={k:int(any(c["rust"]["status"]!="passed" for c in r["cases"])) for k,r in self.r.items()}
        hs=Q.runner_hashes()
        # The frozen report recorded a different physical runner before stack locations were captured.
        for field,path in (("adapter_sha256","resolution_bodies/adapter.mjs"),("lane_sha256","portable_bodies/run.py"),("runner_sha256","resolution_bodies/run.py"),
                           ("selection_sha256","resolution_bodies/sites.cjs"),("manifest_sha256","resolution_bodies/body_manifest.json")):
            hs[path]=self.r["resolution-bodies"][field]
        self.p={"cli_sha256":self.r["portable-bodies"]["binary_sha256"],"probe_sha256":self.r["extraction-bodies"]["probe_sha256"],
            "probe_source_sha256":self.r["extraction-bodies"]["probe_source_sha256"],"runners_sha256":hs,"qualification":"historical local controls"}
    def gate(self):return Q.decide(self.r,self.ex,self.p)
    def test_denominators_are_distinct_and_frozen_failures_remain(self):
        out=self.gate();self.assertEqual(sum(v["attempted"] for v in out["counts"].values()),335)
        self.assertEqual(len(out["raw_failures"]),30);self.assertEqual(out["counts"]["resolution-bodies"]["native_passed"],40)
        self.assertFalse(out["release_gate_pass"])
    def test_linux_qa_does_not_change_raw_outcomes_or_confer_release(self):
        ordinary=self.gate();self.p["qualification"]=Q.QA_SCOPE
        qa=self.gate()
        self.assertEqual(qa["raw_pass"],ordinary["raw_pass"])
        self.assertEqual(qa["raw_failures"],ordinary["raw_failures"])
        for profile in Q.COUNTS:
            self.assertEqual({k:v for k,v in qa["counts"][profile].items() if k!="subject"},
                             {k:v for k,v in ordinary["counts"][profile].items() if k!="subject"})
            self.assertEqual(qa["counts"][profile]["subject"],"library" if profile in Q.LIB else "packaged-linux-qa-cli")
        self.assertFalse(qa["release_gate_pass"])
    def test_synthetic_all_green_qa_still_never_authorizes_release(self):
        # Counterfactual pure decision input, never a native measurement.
        for profile,report in self.r.items():
            for case in report["cases"]:
                case["rust"]={"status":"passed", **({"phase":"body_asserted"} if profile=="resolution-bodies" else {})}
            if profile!="portable-bodies":report["native_passed"]=Q.COUNTS[profile]
            self.ex[profile]=0
        self.p.pop("qualification")
        self.assertTrue(self.gate()["release_gate_pass"])
        self.p["qualification"]=Q.QA_SCOPE
        result=self.gate();self.assertTrue(result["raw_pass"]);self.assertFalse(result["release_gate_pass"])
    def test_same_size_case_forgery_and_missing_profile(self):
        r=self.r["extended-extract"]["cases"];r[0]=r[1]
        with self.assertRaisesRegex(ValueError,"identity"):self.gate()
        self.r.pop("extended-extract")
        with self.assertRaisesRegex(ValueError,"suite missing"):self.gate()
    def test_refusal_status_and_rewritten_tests_do_not_disappear(self):
        r=self.r["resolution-bodies"];r["cases"][0]["rust"]["phase"]="native_index_refused_before_assertions"
        with self.assertRaisesRegex(ValueError,"execution phase"):self.gate()
        self.setUp();self.r["portable-bodies"]["original_test_sha256"]["exclude-config"]="0"*64
        with self.assertRaisesRegex(ValueError,"portable source"):self.gate()
    def test_wrong_archive_probe_adapter_and_exit_refused(self):
        for fault in ("archive","probe","adapter","exit"):
            with self.subTest(fault=fault):
                self.setUp()
                if fault=="archive":self.r["extended-graph"]["binary_sha256"]=self.p["probe_sha256"]
                elif fault=="probe":self.p["probe_source_sha256"]="0"*64
                elif fault=="adapter":self.r["extended-extract"]["adapters_sha256"]["adapter.mjs"]="0"*64
                else:self.ex["resolution-bodies"]=0
                with self.assertRaises(ValueError):self.gate()
    def test_archive_must_contain_same_bytes_not_merely_a_valid_executable(self):
        with tempfile.TemporaryDirectory() as w:
            d=Path(w);archive=d/"codeweave-v1.2.3-x86_64-unknown-linux-gnu.tar.gz";bin=d/"cli";manifest=d/"SHA256SUMS"
            src=Path('/bin/true').read_bytes();bin.write_bytes(src)
            with tarfile.open(archive,"w:gz") as tg:
                info=tarfile.TarInfo("codeweave");info.size=len(src);tg.addfile(info,io.BytesIO(src))
            manifest.write_text(Q.digest(archive)+"  "+archive.name+"\n"+''.join('0'*64+"  codeweave-v1.2.3-"+name+".tar.gz\n" for name in ('aarch64-apple-darwin','x86_64-apple-darwin','aarch64-unknown-linux-gnu')))
            self.assertEqual(Q.bind_archive(archive,manifest,bin)["member_sha256"],Q.digest(bin))
            bin.write_bytes(Path('/bin/false').read_bytes())
            with self.assertRaisesRegex(ValueError,"not the actual verified archive member"):Q.bind_archive(archive,manifest,bin)
    def test_a_real_successful_probe_build_is_required(self):
        from unittest.mock import patch
        with tempfile.TemporaryDirectory() as tmp,patch.object(Q,"clean_revision"),patch.object(Q,"git",return_value=b''):
            root=Path(tmp);cli=root/'cli';probe=root/'probe';log=root/'messages';log.write_text('{"reason":"build-finished","success":true}\n')
            with self.assertRaisesRegex(ValueError,'exact successful'):Q.candidate_provenance(root,'0'*40,cli,probe,log)

class Individual(unittest.TestCase):
    def setUp(self):
        self.working=Q.read(E/"working-controls.json");self.raw=Q.read(E/"working-assertions.json")
    def apply(self):return C.apply(self.raw,self.working)
    def test_exact_three_preserve_every_other_actual_raw_failure(self):
        out=self.apply();self.assertEqual(len(out["semantic_qualifications"]),3);self.assertFalse(out["release_gate_pass"])
        self.assertEqual(len(out["remaining"]),len(self.raw["raw_failures"])-3)
        self.assertTrue(any(f["line"]==4157 for f in out["remaining"]))  # unspecified Scala edition is not adjudicated
    def test_wrong_actual_assertion_diagnostic_or_index_refusal_never_qualifies(self):
        for fault in ("column","second failure","phase","diagnostic","wrong method","raw pass"):
            with self.subTest(fault=fault):
                self.setUp();r=next(f for f in self.raw["raw_failures"] if f["line"]==3753);o=r["outcome"]
                if fault=="column":o["first_source_frame"]["column"]+=1
                elif fault=="second failure":o["failure_count"]=2
                elif fault=="phase":o["phase"]="native_index_refused_before_assertions"
                elif fault=="diagnostic":self.working["cases"][0]["variants"][0]["compiler"]["diagnostics"]=["unrelated failure"]
                elif fault=="wrong method":self.working["cases"][0]["variants"][0]["compiler"]["diagnostics"]=["Main.cs(7,22): error CS0122: Foo.Make(Config) inaccessible"]
                else:self.raw["raw_failures"].remove(r)
                self.assertNotIn(3753,[x["line"] for x in self.apply()["semantic_qualifications"]])
    def test_all_independent_decoy_public_and_corrected_body_mandatory(self):
        for fault in ("callers","callees","db","decoy","corrected","fresh sha"):
            with self.subTest(fault=fault):
                self.setUp();r=self.working["cases"][0];vs=r["variants"]
                good=next(x for x in vs if x["name"]=="corrected")
                if fault in ("callers","callees"):good["links"][0][fault]=False
                elif fault=="db":good["links"][0]["graph"]=False
                elif fault=="decoy":good["links"][1]["callers"]=True
                elif fault=="corrected":r["corrected_body"]={"status":"failed"}
                else:
                    vs[0]["source_sha256"]="0"*64
                    with self.assertRaisesRegex(ValueError,"unbound"):self.apply()
                    continue
                self.assertNotIn(3753,[x["line"] for x in self.apply()["semantic_qualifications"]])
    def test_swapping_compiler_kind_or_successful_artifact_cannot_qualify(self):
        v=next(x for x in self.working["cases"][2]["variants"] if x["name"]=="corrected");v["compiler"]["kind"]="mono"
        with self.assertRaisesRegex(ValueError,"mixed compiler identities"):self.apply()
        self.assertFalse(C.compile_ok(C.plans()[2],{"compiler":"valid"},v["compiler"]))
        self.working["cli_sha256"]="0"*64
        with self.assertRaisesRegex(ValueError,"artifact"):self.apply()

    def test_go_invalid_exit_compatibility_requires_exact_independent_controls(self):
        # Actual hosted P91 run 51844577023, original L4043 literal compiler
        # observation; applied to the frozen control fixture only to exercise
        # decision rules, not to manufacture a new hosted measurement.
        observed={"kind":"go","version":"go version go1.26.11 linux/amd64","exit":2,
                  "diagnostics":["main.go:6:17: multiple-value With(Config{}) (value of type (*Foo, error)) in single-value context"]}
        plan=next(p for p in C.plans() if p["line"]==4043)
        literal=next(v for v in plan["variants"] if v["name"]=="literal")
        valid=next(v for v in plan["variants"] if v["name"]=="corrected")

        def hosted_status():
            self.setUp()
            case=next(r for r in self.working["cases"] if r["line"]==4043)
            for variant in case["variants"]:
                variant["compiler"]["version"]=observed["version"]
            case["variants"][0]["compiler"]=copy.deepcopy(observed)
            return case

        case=hosted_status()
        original_raw=copy.deepcopy(self.raw)
        out=self.apply()
        self.assertIn(4043,[r["line"] for r in out["semantic_qualifications"]])
        self.assertEqual(self.raw,original_raw)
        self.assertEqual(out["raw_failures"],original_raw["raw_failures"])
        self.assertFalse(out["raw_pass"])
        # Frozen historical report still has other unresolved assertions.
        self.assertFalse(out["release_gate_pass"])
        self.assertTrue(C.compile_ok(plan,literal,dict(observed,exit=1)))
        self.assertTrue(C.compile_ok(plan,valid,dict(observed,exit=0,diagnostics=[])))

        for fault in (
            dict(observed,exit=0),dict(observed,exit=3),dict(observed,exit=127),
            dict(observed,exit=-9),dict(observed,exit=True),dict(observed,exit=2.0),
            dict(observed,kind="roslyn"),dict(observed,diagnostics=[]),
            dict(observed,diagnostics=["unrelated failure"]),
            dict(observed,diagnostics=observed["diagnostics"]*2),
        ):
            with self.subTest(fault=fault):
                self.assertFalse(C.compile_ok(plan,literal,fault))
        self.assertFalse(C.compile_ok(plan,valid,dict(observed,exit=2,diagnostics=[])))
        self.assertFalse(C.compile_ok(plan,valid,dict(observed,exit=0)))

        for fault in ("wrong-exit","different-diagnostic","multiple-diagnostics",
                      "literal-link","corrected-compiler","corrected-graph","corrected-callees",
                      "corrected-callers","corrected-body","no-call-link"):
            with self.subTest(fault=fault):
                case=hosted_status()
                variants={v["name"]:v for v in case["variants"]}
                if fault=="wrong-exit":variants["literal"]["compiler"]["exit"]=3
                elif fault=="different-diagnostic":variants["literal"]["compiler"]["diagnostics"]=["unrelated failure"]
                elif fault=="multiple-diagnostics":variants["literal"]["compiler"]["diagnostics"]*=2
                elif fault=="literal-link":variants["literal"]["links"][0]["graph"]=True
                elif fault=="corrected-compiler":variants["corrected"]["compiler"]["exit"]=2
                elif fault=="corrected-graph":variants["corrected"]["links"][0]["graph"]=False
                elif fault=="corrected-callees":variants["corrected"]["links"][0]["callees"]=False
                elif fault=="corrected-callers":variants["corrected"]["links"][0]["callers"]=False
                elif fault=="corrected-body":case["corrected_body"]={"status":"failed"}
                elif fault=="no-call-link":variants["no-call"]["links"][0]["graph"]=True
                self.assertNotIn(4043,[r["line"] for r in self.apply()["semantic_qualifications"]])

        # This portability rule is Go-specific; C# invalid exit2 stays red.
        cp=C.plans()[0];cv=cp["variants"][0]
        self.assertFalse(C.compile_ok(cp,cv,dict(self.working["cases"][0]["variants"][0]["compiler"],exit=2)))
