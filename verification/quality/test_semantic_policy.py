"""Verification-only tests. Altered inputs are counterfactual and never reported as candidate behavior."""
import copy,json,unittest
from semantic_policy import assess
from source_truth import HERE,SETS,evaluate
class ExactPairs(unittest.TestCase):
    def setUp(self):
        load=lambda path:json.loads(path.read_bytes());f=HERE/"e75ebbb"
        self.r=load(HERE/"semantic/e75-observed.json");self.sha=self.r["binary_sha256"]
        self.old={k:load(HERE/"b9ab135"/k)for k in SETS};self.raw={k:load(f/k)for k in SETS}
        self.static=load(f/"adjudicated.json");self.cli=load(f/"public-cli-controls.json")
    def gate(self):return evaluate(self.raw,self.old,self.static,self.cli,self.sha,self.r)
    def test_exact_five_leave_prior_three_and_unrelated_conditions_red(self):
        decision=self.gate();self.assertFalse(decision["raw_inclusion_pass"]);self.assertFalse(decision["source_truth_pass"])
        self.assertEqual(len(decision["reviewed_source_omissions"]),3)
        self.assertEqual(len(decision["additional_verified_source_relationships"]),5)
        self.assertEqual(len(decision["other_failures"]),17)
        self.assertTrue(any("vue-store-extraction" in r for r in decision["other_failures"]))
    def test_raw_sample_swap_at_fixed_count_fails(self):
        obs=self.raw["framework-integrations.json"]["cases"]
        cfg=next(r for r in obs if r["test"].startswith("binds @Value"))
        old=cfg["cross_file"];self.assertIsNotNone(old["example_not_found"])
        old["example_not_found"][2][2]="unrelated-other-key"
        with self.assertRaisesRegex(ValueError,"missing witness"):self.gate()
    def test_changed_fresh_denominator_and_unknown_anchor_rejected(self):
        r=self.r["cases"][0];dom=next(iter(r["domains"].values()))
        dom["reference"][0][0][2]="unreviewed"
        with self.assertRaisesRegex(ValueError,"reference pair set"):self.gate()
    def test_ordinary_new_miss_is_not_consumed_with_a_reviewed_pair(self):
        r=self.r["cases"][0];d=r["domains"]["cross_file"]
        new=next(e for e in d["reference"] if e not in d["missing"]);d["missing"].append(new)
        obs=d["raw_facts"];obs["exact"]-=1
        raw=next(x for x in self.raw["framework-integrations.json"]["cases"] if x["test"]==r["test"])
        raw["cross_file"]["exact"]-=1
        result=self.gate()
        self.assertTrue(any("unadmitted" in gap and r["test"] in gap for gap in result["other_failures"]))
    def test_wrong_digest_fixture_or_missing_repair_never_pass(self):
        for change in ("sha","source","repair","test","control"):
            x=copy.deepcopy(self.r);r=x["cases"][0]
            if change=="sha":x["binary_sha256"]="0"*64
            elif change=="source":r["source_sha256"].clear()
            elif change=="repair":r["variants"].pop()
            elif change=="test":r["test"]="another test"
            else:r["variants"][1]["checks"].pop()
            with self.subTest(change=change),self.assertRaises(ValueError):assess(x,self.sha)
    def test_public_repair_and_literal_endpoints_are_mandatory(self):
        for field in ("public","public_root_exact","graph","endpoints_present"):
            x=copy.deepcopy(self.r);r=x["cases"][0]
            c=next(k for k in r["variants"][1]["checks"] if k["graph"]) if field in ("public","graph") else r["variants"][0]["checks"][0]
            c[field]=False
            _,accepted,errs=assess(x,self.sha)
            self.assertTrue(errs);self.assertFalse(any(a["case"]==r["id"] for a in accepted))
    def test_reintroduced_wrong_direct_call_fails_even_with_numeric_parity(self):
        r=self.r["cases"][0];d=r["domains"]["cross_file"];d["missing"].clear()
        d["raw_facts"].update(exact=len(d["reference"]),relaxed=len(d["reference"]),example_not_found=None)
        _,acc,errs=assess(self.r,self.sha)
        self.assertTrue(any("reappeared" in x for x in errs));self.assertFalse(any(a["case"]==r["id"] for a in acc))
