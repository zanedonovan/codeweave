"""Actual prior CLI observations plus one-field counterfactuals of the release verifier, never product results."""
import copy,json,unittest
from unittest.mock import patch
import semantic_navigation as nav
from source_truth import HERE, SETS, evaluate

def load(p): return json.loads(p.read_bytes())
def dataset(p): return {f:load(p/f) for f in SETS}

class Navigation(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        p=HERE/"1d543ae"
        cls.n=load(HERE/"semantic/navigation-1d543ae.json");cls.sha=cls.n["binary_sha256"]
        cls.raw=dataset(p);cls.old=dataset(HERE/"b9ab135");cls.static=load(p/"adjudicated.json")
        cls.cli=load(p/"public-cli-controls.json");cls.first=load(p/"additional-source-controls.json")
    def gate(self,n=None,raw=None):
        return evaluate(raw or self.raw,self.old,self.static,self.cli,self.sha,self.first,n or self.n)
    def selected(self,id):
        p=next(x for x in nav.plans() if x["id"]==id);r=next(x for x in self.n["cases"] if x["id"]==id)
        return copy.deepcopy(p),copy.deepcopy(r)
    def test_independent_working_digest_has_all_twelve_but_raw_did_not_change(self):
        r=load(HERE/"semantic/navigation-working.json")
        self.assertNotEqual(r["binary_sha256"],self.sha)
        _,admitted,gaps=nav.evaluate(r,r["binary_sha256"])
        self.assertEqual(gaps,[]);self.assertEqual(len(admitted),12);self.assertEqual(len(r["cases"]),8)
        with self.assertRaisesRegex(ValueError,"provenance"):self.gate(n=r)
    def test_existing_five_navigation_proofs_do_not_authorize_red_sites_or_grpc(self):
        ans=self.gate()
        self.assertFalse(ans["raw_inclusion_pass"]);self.assertFalse(ans["source_truth_pass"])
        self.assertEqual(len(ans["reviewed_source_omissions"]),3)
        new=[x["case"] for x in ans["additional_verified_source_relationships"]]
        self.assertCountEqual(new,["kotlin-import"]*2+["spring-override","spring-value-spelling","fabric","router-jsx","hoc-jsx","rn-objc-event","rn-wrapper-event","rn-android-event"])
        self.assertTrue(any("grpc-stubs/registered" in x for x in ans["other_failures"]))
        self.assertTrue(any("tentative site" in x for x in ans["other_failures"]))
    def test_callbacks_and_render_kinds_must_be_public_and_have_exact_tag(self):
        for case in ("hoc-jsx","rn-wrapper-event"):
            p,r=self.selected(case);idx=0 if case=="hoc-jsx" else 1;v,o=p["variants"][idx],r["variants"][idx]
            c=next(x for x in o["checks"] if x["graph"])
            for edit in ("label","walk","kind","graph","declaration"):
                with self.subTest(case=case,edit=edit):
                    bad=copy.deepcopy(o);e=next(x for x in bad["checks"] if x["edge"]==c["edge"])
                    if edit=="label":e["synthesized_by"]=["unqualified-fact"]
                    if edit=="walk":e["walks"]["impact"]=None
                    if edit=="kind":
                        e["edge"][1]="calls"
                        with self.assertRaises(ValueError):nav.compare(case,v,bad)
                        continue
                    if edit=="graph":e["graph"]=False
                    if edit=="declaration":e["public_declarations"][0]=False
                    self.assertTrue(nav.compare(case,v,bad))
    def test_disappearing_binding_required(self):
        p,r=self.selected("rn-objc-event");v,o=p["variants"][-1],r["variants"][-1]
        self.assertEqual(nav.compare(p["id"],v,o),[])
        o["checks"][1]["graph"]=True
        self.assertTrue(nav.compare(p["id"],v,o))
    def test_missing_method_requires_exact_public_noncallable_site_owner_and_source(self):
        p,r=self.selected("expo-platforms");v,o=p["variants"][0],r["variants"][0];s=v["sites"][0]
        self.assertTrue(nav.compare(p["id"],v,o))   # previously missing real site
        # Independently designed data, not a claimed observation of the old candidate.
        c=o["sites"][0]
        c.update(public_declaration=True,owners=[s["owner"]],records=[{"utf16":s["utf16"],"metadata":s["metadata"]}])
        self.assertEqual(nav.compare(p["id"],v,o),[])
        for fault in ("wrong-path","lexeme","owner","second-record","callable","call","not-public","declared","other-line"):
            with self.subTest(fault=fault):
                x=copy.deepcopy(o);c=x["sites"][0]
                if fault=="wrong-path":
                    c["node"][0]="sibling/BatteryModule.kt"
                    with self.assertRaisesRegex(ValueError,"lexical sites"):nav.compare(p["id"],v,x)
                    continue
                if fault=="lexeme":c["literal_text"]="other"
                if fault=="owner":c["owners"][0][3]+=1
                if fault=="second-record":c["records"]*=2
                if fault=="callable":c["records"][0]["metadata"]["callable"]=True
                if fault=="call":c["non_containment"]=[p["omissions"][0]["pair"]]
                if fault=="other-line":c["public_same_named_callables"]=[["android/BatteryModule.kt","method","getBatteryLevelAsync",4,4]]
                if fault=="not-public":c["public_declaration"]=False
                if fault=="declared":x["checks"][0]["public_declarations"][0]=True
                self.assertTrue(nav.compare(p["id"],v,x))
    def test_utf16_quotes_and_out_of_range_offsets(self):
        self.assertEqual(nav.verified_lexeme('☑🦊Hello!',3,8),"Hello")
        for a,b in [(0,5),(-1,4),(1,1),(3,2),(True,2)]:
            with self.subTest(a=a,b=b),self.assertRaises(ValueError):nav.verified_lexeme("word",a,b)
        with self.assertRaises(UnicodeError):nav.verified_lexeme("🦊",1,2)
    def test_unknown_coverage_cannot_be_overwritten(self):
        dom,receipt=next(iter(__import__('semantic_policy').assess(self.first,self.sha)[0].items()))
        with patch.object(nav,"evaluate",return_value=({dom:receipt},[],[])):
            with self.assertRaisesRegex(ValueError,'overlapping'):self.gate()
    def test_same_size_raw_witness_swap_and_unchecked_source_fail(self):
        raw=copy.deepcopy(self.raw)
        literal=next(x for x in raw["native-and-app.json"]["cases"] if x["suite"]=="rn-event-channel.test.ts" and "ObjC" in x["test"])
        literal["cross_file"]["example_not_found"][0][2]="FakeSameCount"
        with self.assertRaisesRegex(ValueError,"missing witness"):self.gate(raw=raw)
        n=copy.deepcopy(self.n);n["cases"][0]["variants"][1]["inputs"].clear()
        with self.assertRaisesRegex(ValueError,"control bytes"):self.gate(n=n)
        n=copy.deepcopy(self.n);n["cases"][0]["domains"]["cross_file"]["reference"].pop()
        with self.assertRaisesRegex(ValueError,"reference pair set"):self.gate(n=n)
