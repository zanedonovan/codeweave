from collections import Counter
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from public_mcp import exact_search, node_witness
from public_sync import compare, EDIT, apply_edit


class PublicRepoControls(unittest.TestCase):
    def test_graph_multiplicity_and_wrong_direction_are_not_hidden(self):
        left={"edges":Counter({json.dumps(["a","calls","b"]):2})}
        near={"edges":Counter({json.dumps(["a","calls","b"]):1,json.dumps(["b","calls","a"]):1})}
        result=compare(left,near)["edges"]
        self.assertFalse(result["equal"]);self.assertEqual((result["common"],result["incremental_only"],result["fresh_only"]),(1,1,1))
        self.assertNotEqual(result["incremental"]["sha256"],result["fresh"]["sha256"])
    def test_exact_name_not_merely_text_in_search_output(self):
        raw="**Search Results (2 found)**\n\n**someone_else** (function)\nfile.rs:7\n`looks_generated`\n\n**looks_generated** (method)\nother.rs:20\n"
        self.assertEqual(exact_search(raw,"looks_generated",True,True),[["looks_generated","method","other.rs",20]])
        self.assertEqual(exact_search(raw,"someone",True,True),[])
    def test_unrelated_node_caller_is_not_credited(self):
        rep="**looks_generated** (function)\n\n**Location:** crates/core/src/search.rs:150\n**Called by ←** search (wrong.rs:6)\n"
        self.assertFalse(node_witness(rep,True)["caller_search_at_6"])
        s=dict(id="S",filePath="crates/core/src/search.rs",startLine=150,name="looks_generated",kind="function")
        n=dict(id="Q",filePath="crates/core/src/search.rs",startLine=6,name="search",kind="function")
        e=dict(kind="references",**{"from":{"id":"Q"},"to":{"id":"S"}})
        s["callers"]={"nodes":[n],"edges":[e]}
        self.assertFalse(node_witness(json.dumps({"nodes":[s]}),False)["caller_search_at_6"])
        e["kind"]="calls";e["from"],e["to"]=e["to"],e["from"]
        self.assertFalse(node_witness(json.dumps({"nodes":[s]}),False)["caller_search_at_6"])
    def test_refuse_different_source_even_when_it_contains_both_name_sites(self):
        with TemporaryDirectory() as w:
            root=Path(w);p=root/EDIT;p.parent.mkdir(parents=True)
            p.write_text("looks_generated looks_generated")
            with self.assertRaises(ValueError):apply_edit(root)


if __name__=="__main__":unittest.main()
