"""Contract checks for the reference-fixture acceptance gate."""
from copy import deepcopy
import unittest

from check_reference import PIN, measure


class ReferenceGate(unittest.TestCase):
    def setUp(self):
        self.binary = "a" * 64
        self.labels = ["cross_file"]
        self.control = {
            "reference": PIN,
            "binary_sha256": self.binary,
            "cases": [{"suite": "frameworks-integration.test.ts", "test": "case",
                       "files": {"a.py": "b" * 64}, "port": "indexed", "reference": "indexed",
                       "cross_file": {"reference": 1, "exact": 1}}],
        }

    def run_case(self, change=None):
        candidate = deepcopy(self.control)
        if change:
            change(candidate)
        return measure(candidate, self.control, 1, self.labels, self.binary)

    def test_exact_and_conservative_abstention(self):
        self.assertEqual(self.run_case(), ([], {"cross_file": [1, 1]}))
        def abstain(d):
            row = d["cases"][0]
            row["port"] = "timeout"
            row["cross_file"]["exact"] = 0
        self.assertEqual(self.run_case(abstain), ([("frameworks-integration.test.ts", "case")],
                                                {"cross_file": [0, 1]}))

    def test_missing_duplicate_untrusted_or_changed_reports_refused(self):
        for edit in [
            lambda d: d.update(reference="other"),
            lambda d: d.update(binary_sha256="b" * 64),
            lambda d: d["cases"].clear(),
            lambda d: d["cases"].append(d["cases"][0]),
            lambda d: d["cases"][0]["files"].update({"a.py": "c" * 64}),
            lambda d: d["cases"][0].update(reference="timeout"),
            lambda d: d["cases"][0].update(port="timeout"),
            lambda d: d["cases"][0]["cross_file"].update(reference=0, exact=0),
            lambda d: d["cases"][0]["cross_file"].update(exact=7),
            lambda d: d["cases"][0]["cross_file"].update(exact=True),
        ]:
            with self.subTest(edit=edit), self.assertRaises(ValueError):
                self.run_case(edit)

    def test_synthesis_labels_not_interchangeable(self):
        row = self.control["cases"][0]
        row.update(rust="indexed", upstream="indexed", observed={"expected": {"reference": 2, "found_in_rust": 1}})
        self.labels = ["observed"]
        self.assertEqual(self.run_case(), ([], {"reference-tagged": [1, 2]}))
        with self.assertRaises(ValueError):
            self.run_case(lambda d: d["cases"][0].update(observed={"new": {"reference": 2, "found_in_rust": 2}}))


if __name__ == "__main__":
    unittest.main()
