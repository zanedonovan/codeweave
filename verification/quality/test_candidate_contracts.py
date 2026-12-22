"""Fail-closed release-gate checks; repaired green controls below are explicitly synthetic."""
import copy,json,unittest
from candidate_contracts import HERE,cli,graph,authority,original
class CandidateContracts(unittest.TestCase):
    def setUp(self):
        self.obs=HERE/"checkout/observations"
    def test_native_mismatch_informational_and_explicit_complete(self):
        for file,profile,rc in (("native","native",1),("explicit","upstream-local",0)):
            r=json.loads((self.obs/(file+".json")).read_text());d=r["binary_sha256"]
            self.assertIn("/8",cli(r,d,profile,rc))
            for bad,key in ((d+"x","digest"),(1-rc,"rc")):
                with self.assertRaises(ValueError):cli(r,bad if key=="digest" else d,profile,bad if key=="rc" else rc)
            short=copy.deepcopy(r);short["cases"].pop()
            with self.assertRaises(ValueError):cli(short,d,profile,rc)
            short=copy.deepcopy(r);short["cases"][0]["port_predicates"].pop("source")
            with self.assertRaises(ValueError):cli(short,d,profile,rc)
            if profile=="upstream-local":
                r["cases"][0]["port_predicates"]["source"]=False;r["cases"][0]["port_passed"]=False
                with self.assertRaises(ValueError):cli(r,d,profile,1)
    def test_public_graph_checks_inputs_all_edges_and_affected_independently_of_flag(self):
        r=original("graph");d=r["binary_sha256"]
        with self.assertRaises(ValueError):graph(r,d)
        # Simulated repaired check to isolate independent authority predicates. Not a candidate run.
        r["source_truth_pass"]=True;r["source_truth_failures"]=[]
        for scope in r["scopes"].values():
            for case in scope["graph"]["source_controls"]:case["port"]=case["expected"]
            scope["test_impact"]={"changed":"crates/core/src/store.rs","expected_test":"crates/core/tests/graph_store.rs","test_sha256":"da6bf9f8b60614f92041887228c6ffc4a265244424d1da3268eb40290d041ce1","import_line":1,"use_line":52,"reference":{"exit":0,"tests":[],"found":False},"port":{"exit":0,"tests":["crates/core/tests/graph_store.rs"],"found":True}}
        r["scopes"]["scoped"]["queries"]["port"]["affected"]["affected_tests"].append("crates/core/tests/graph_store.rs")
        self.assertIn("8 source",graph(r,d))
        for mode in ("drop-scope","drop-control","forbidden","reduced-input","missing-affected","full-impact","spoof-impact","counterfeit-test","wrong-artifact"):
            x=copy.deepcopy(r);s=x["scopes"]["scoped"];bad=d
            if mode=="drop-scope":x["scopes"].pop("full")
            elif mode=="drop-control":s["graph"]["source_controls"].pop(0)
            elif mode=="forbidden":s["graph"]["source_controls"][-1]["port"]=True
            elif mode=="reduced-input":x["scopes"]["full"]["manifest"]["files"]-=1
            elif mode=="missing-affected":s["queries"]["port"]["affected"]["affected_tests"]=[]
            elif mode=="full-impact":x["scopes"]["full"]["test_impact"]["port"]={"exit":0,"tests":[],"found":False}
            elif mode=="spoof-impact":x["scopes"]["full"]["test_impact"]["port"]["tests"]=[]
            elif mode=="counterfeit-test":s["test_impact"]["test_sha256"]="wrong"
            else:bad+="x"
            with self.subTest(mode=mode),self.assertRaises(ValueError):graph(x,bad)
    def test_authority_requires_current_code_all_named_tests_and_actual_kills(self):
        r=json.loads((self.obs/"mutation.json").read_text());root=HERE.parents[1]
        # The example's measured module may no longer be current; verify current identity, test independent guards.
        from candidate_contracts import sha
        for k in r["inputs"]:
            if k.endswith(":safe_root"):
                data=(root/k.split(":")[0]).read_text();i=data.index("fn safe_root(root: &Path) -> Result<PathBuf> {");r["inputs"][k]=sha(data[i:data.index("\n}",i)+2].encode())
            else:r["inputs"][k]=sha((root/k).read_bytes())
        authority(r,root)
        for k in ("missing","unviable","survived","old-source","wrong-test"):
            x=copy.deepcopy(r)
            if k=="missing":x["results"].pop()
            elif k=="old-source":x["inputs"]["crates/cli/src/compat/checkout.rs"]="old"
            elif k=="wrong-test":x["results"][0]["test"]="changed"
            else:x["results"][0]["outcome"]=k
            with self.subTest(mode=k),self.assertRaises(ValueError):authority(x,root)
