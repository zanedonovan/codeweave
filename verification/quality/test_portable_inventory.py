"""Integrity checks for the original-test inventory, not subject-program tests."""
from copy import deepcopy
import unittest
from behavior_inventory import PIN, PORTABLE_COUNTS, PORTABLE_GROUPS, mark_portable

class PortableInventory(unittest.TestCase):
    def setUp(self):
        self.files, self.rows = {}, []
        for n, count in PORTABLE_COUNTS.items():
            f = f"__tests__/{n}.test.ts"
            cases = [{"title": f"case {i}", "full_title": f"{PORTABLE_GROUPS[n]} case {i}"} for i in range(count)]
            self.files[f] = {"cases": cases, "source_sha256": n}
            self.rows.extend({"file": f, "test": c["full_title"], "reference": {"status":"passed"},
                              "rust":{"status":"passed"}} for c in cases)
        self.report = {"upstream":PIN, "binary_sha256":"bin", "port_adapter_sha256":"adapter",
                       "original_test_sha256":{n:n for n in PORTABLE_COUNTS}, "cases":self.rows}

    def test_equal_title_leaves_in_different_suites_and_a_real_native_failure(self):
        self.report["cases"][0]["rust"] = {"status":"failed"}
        self.assertEqual(mark_portable(self.report, self.files, "bin", "adapter"), {"passed":13,"failed":1})
        for f in self.files.values():
            self.assertTrue(all("unchanged_vitest_body" in s["evidence"] for s in f["cases"]))

    def test_different_real_declaration_from_the_same_file_cannot_replace_a_selected_body(self):
        r = deepcopy(self.report)
        f = r["cases"][0]["file"]
        self.files[f]["cases"].append({"title":"real loader case",
                                        "full_title":"include loader (spannercg.json) real loader case"})
        r["cases"][0]["test"] = self.files[f]["cases"][-1]["full_title"]
        with self.assertRaises(ValueError):
            mark_portable(r,self.files,"bin","adapter")

    def test_missing_duplicated_skipped_miscoped_or_misattributed_body_cannot_count(self):
        for fault in ("count","dupe","bad-parent","skip","revision","suite","binary","adapter","hash","reference"):
            r = deepcopy(self.report)
            if fault == "count": r["cases"].pop()
            elif fault == "dupe": r["cases"][1] = r["cases"][0]
            elif fault == "bad-parent": r["cases"][0]["test"] = "forged parent case 0"
            elif fault == "skip": r["cases"][0]["rust"]["status"] = "skipped"
            elif fault == "revision": r["upstream"] = "future"
            elif fault == "suite": r["cases"][0]["file"] = "not-in-suite.ts"
            elif fault == "binary": r["binary_sha256"] = "wrong"
            elif fault == "adapter": r["port_adapter_sha256"] = "wrong"
            elif fault == "hash": r["original_test_sha256"]["android-res-exclusion"] = "different"
            elif fault == "reference": r["cases"][0]["reference"]["status"] = "failed"
            with self.subTest(fault=fault), self.assertRaises(ValueError):
                mark_portable(r,deepcopy(self.files),"bin","adapter")
