import copy
import tempfile
import unittest
from pathlib import Path

import graph_body_inventory as g
from scoped_body_inventory import attach


class DeclaredEvidence(unittest.TestCase):
    def test_graph_cli_and_library_cannot_substitute_for_one_another(self):
        support = {"verification/"+p: g.sha((g.VERIFICATION/p).read_bytes()) for p in g.SUPPORT["graph"]}
        m = {"binary_sha256": "a"*64, "graph_probe_sha256": "b"*64}
        record = {"upstream": g.PIN, "cli_sha256": m["binary_sha256"], "sdk_probe_sha256": m["graph_probe_sha256"], "source_sha256": support}
        g.identities("graph", record, m)
        with self.assertRaises(ValueError):
            g.identities("graph", {**record, "sdk_probe_sha256":m["binary_sha256"]}, {**m, "graph_probe_sha256":m["binary_sha256"]})
        for change in ({"sdk_probe_sha256": m["binary_sha256"]}, {"cli_sha256": m["graph_probe_sha256"]}, {"source_sha256": {}}, {"upstream":"wrong"}):
            with self.assertRaises(ValueError):
                g.identities("graph", {**record, **change}, m)

    def test_overlapping_observations_do_not_create_new_declarations(self):
        name, title = "graph.test.ts", "A graph test has one root"
        files = {"__tests__/"+name: {"cases": [{"line": 10, "title":"has one root", "evidence":{"unchanged_extended_graph":{"prior": True}}}]}}
        ast = {(name, title): {"file":name,"title":title,"line":10,"expect_sites":1}}
        raw = {"file":name,"title":title,"line":10,"expect_sites":1,"reference":{"status":"passed"},"rust":{"status":"failed","failure":"unmatched raw graph"}}
        mark = "unchanged_declared_graph"
        counts = attach("declared", {"cases":[raw]}, ast, files, mark)
        self.assertEqual((counts["paired"], counts["passed"]), (1, 0))
        site = files["__tests__/"+name]["cases"]
        self.assertEqual(len(site), 1)
        self.assertEqual(len(site[0]["evidence"]), 2)
        self.assertEqual(site[0]["evidence"][mark]["port"]["status"], "failed")
        for changed in ({"line":11},{"title":"a different real test"},{"reference":{"status":"unasserted"}},{"rust":None}):
            with self.assertRaises(ValueError):
                attach("declared", {"cases":[{**raw, **changed}]}, ast, copy.deepcopy(files), mark+"_bad")
        with self.assertRaises(ValueError):
            attach("declared", {"cases":[]}, ast, files, mark+"_missing")

    def test_loop_parameter_rows_keep_seven_outcomes_on_one_site(self):
        names = ["mcp-files-path-normalization.test.ts", "same-name-disambiguation.test.ts"]
        dynamic = chr(96)+"treats path=${JSON.stringify(rootish)} as project root"+chr(96)
        files = {"__tests__/"+n: {"cases":[]} for n in names}
        files["__tests__/"+names[0]]["cases"].append({"line":70,"title":dynamic})
        rows = {}
        for file in names:
            for i in range(6):
                line, title = 100+i, "finite x"+str(i)
                files["__tests__/"+file]["cases"].append({"line":line,"title":title})
                rows[(file,title)]={"file":file,"title":title,"line":line,"expect_sites":1}
        for i in range(7):
            t="root fixture "+str(i); rows[(names[0],t)]={"file":names[0],"title":t,"line":70,"expect_sites":1}
        passed = {"status":"passed"}
        report={"cases":[{**x,"native":passed,"reference":passed} for x in rows.values()], "sdk_transport_sha256":g.sha((g.VERIFICATION/"config_navigation/adapter.mjs").read_bytes())}
        counts = g.attach_navigation(report, rows, files, "unchanged_declared_navigation")
        self.assertEqual((counts["paired"],counts["passed"]),(19,19))
        root=files["__tests__/"+names[0]]["cases"][0]
        self.assertEqual(len(root["evidence"]["unchanged_declared_navigation"]),7)
        fake=copy.deepcopy(report);fake["cases"][-1]=fake["cases"][-2]
        with self.assertRaises(ValueError):
            g.attach_navigation(fake,rows,copy.deepcopy(files),"fake")

    def test_later_required_profiles_are_not_silently_optional(self):
        with tempfile.TemporaryDirectory() as tmp:
            d=Path(tmp)
            self.assertEqual(g.join(d, {}, d, {}), ({}, []))
            for group in ("graph","java","bindings","navigation","not-a-profile"):
                with self.assertRaises(ValueError):
                    g.join(d, {}, d, {"required_graph_body_profiles":[group]})

if __name__ == "__main__":
    unittest.main()
