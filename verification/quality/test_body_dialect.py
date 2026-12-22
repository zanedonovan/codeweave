"""Actual dialect controls, with explicit corruptions to check the release decision rejects them."""
import unittest
from whole_body import read,HERE
import body_dialect as D

class Dialect(unittest.TestCase):
    def setUp(self):
        self.p=read(HERE/"body-gate/scala-working-controls.json")
        self.raw=read(HERE/"body-gate/scala-working-assertions.json")
    def gate(self):return D.apply(self.raw,self.p)
    def test_exact_literal_remains_failed_and_other_bodies_not_excused(self):
        out=self.gate()
        self.assertEqual([x["line"] for x in out["semantic_qualifications"]],[4157])
        self.assertEqual(len(out["remaining"]),len(self.raw["raw_failures"])-1)
        self.assertFalse(out["raw_pass"]);self.assertFalse(out["release_gate_pass"])
        self.assertEqual(out["raw_failures"],self.raw["raw_failures"])
    def test_compiler_identity_and_raw_origin_cannot_be_substituted(self):
        for fault in ("wrong-compiler","wrong-frame","unexpected-pass","wrong-failure","wrong-title","extra-failure"):
            with self.subTest(fault=fault):
                self.setUp();r=next(f for f in self.raw["raw_failures"] if f["line"]==4157);o=r["outcome"]
                if fault=="wrong-compiler":self.p["compiler"]["outcomes"][0]["compiled"]=True
                elif fault=="wrong-frame":o["first_source_frame"]["column"]=51
                elif fault=="unexpected-pass":self.raw["raw_failures"].remove(r)
                elif fault=="wrong-failure":o["failure"]="unrelated assertion"
                elif fault=="wrong-title":r["title"]="other"
                else:o["failure_count"]=2
                self.assertFalse(self.gate()["semantic_qualifications"])
    def test_warm_withdrawal_edition_provenance_and_both_public_directions_required(self):
        for fault in ("stale-after-removal","ambiguous","decoy","false-reverse","missing-forward","changed-setting","source","false-version","missing-corrected","case-negative","stale-database"):
            with self.subTest(fault=fault):
                self.setUp();u={s["scenario"]:s for s in self.p["warm"]};good=u["scala3"]
                if fault=="stale-after-removal":u["removed"]["links"][0]["callers"]=True
                elif fault=="ambiguous":u["ambiguous"]["links"][0]["graph"]=True
                elif fault=="decoy":good["links"][1]["callers"]=True
                elif fault=="false-reverse":good["links"][0]["callers"]=False
                elif fault=="missing-forward":good["links"][0]["callees"]=False
                elif fault=="changed-setting":good["setting_sha256"]="0"*64
                elif fault=="source":u["case-class-scala2"]["source_sha256"]=D.SRC
                elif fault=="false-version":good["stored_basis"][0]["scalaVersion"]=None
                elif fault=="missing-corrected":self.p["corrected_bodies"]["scala3"]={"status":"failed"}
                elif fault=="case-negative":u["case-class-scala2"]["links"][0]["graph"]=False
                else:good["links"][0]["graph"]=False
                self.assertFalse(self.gate()["semantic_qualifications"])
    def test_wrong_binary_or_missing_control_fails_closed(self):
        self.p["cli_sha256"]="0"*64
        with self.assertRaisesRegex(ValueError,"not bound"):self.gate()
        self.setUp();del self.p["warm"][3]
        with self.assertRaisesRegex(ValueError,"missing"):self.gate()
