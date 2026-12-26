"""Exact official Node executable identity, independent of version strings."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import fresh_runtime_matrix as F
import reference_build as R


class NodePin(unittest.TestCase):
    def test_exact_official_digest_and_same_version_mismatch(self):
        official='33a44002e9325102d5c6b62ded489d780fa5de598991538bc3c83187718ce48f'
        old_local='564f3d4289b0ce68b048c6ec3555e7b37154ff4419409c7f1319ab211609d9cd'
        self.assertEqual(F.NODE_SHA,official)
        path=Path('/reference/bin/node')
        with patch.object(F.Q,'digest',return_value=official):
            self.assertEqual(F.check_node_runtime(path),official)
        for actual in (old_local,'0'*64):
            with self.subTest(actual=actual),patch.object(F.Q,'digest',return_value=actual):
                with self.assertRaisesRegex(ValueError,'unreviewed Node runtime: sha256='+actual):
                    F.check_node_runtime(path)
                with self.assertRaisesRegex(ValueError,'unreviewed Node runtime: sha256='+actual):
                    R.tool_info(path)

    def test_real_unreviewed_bytes_refused(self):
        with tempfile.TemporaryDirectory() as work:
            node=Path(work)/'node';node.write_bytes(b'v24.24.0')
            with self.assertRaisesRegex(ValueError,F.Q.digest(node)):
                F.check_node_runtime(node)
