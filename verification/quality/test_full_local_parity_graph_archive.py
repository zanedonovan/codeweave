"""Synthetic custody/selector controls, not measured body outcomes."""
import os,shutil,subprocess,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
import graph_archive_profiles as G
import extraction_shards as E
import fresh_runtime_matrix as F
class GraphArchiveCustody(unittest.TestCase):
    def test_exact_profiles_and_no_probe_substitution(self):
        p=G.profiles()
        self.assertEqual([x['count'] for x in p.values()],[33,17,18,3])
        keys={(f,n) for v in p.values() for f,lines in v['sites'].items() for n in lines}
        self.assertEqual(len(keys),71)
        self.assertFalse(keys & {(f,n) for v in E.profiles().values() for f,lines in v['sites'].items() for n in lines})
        for name in p:
            self.assertTrue(F.is_graph(name))
            self.assertFalse(F.is_probe(name))
            self.assertEqual(F.binding_key(name),'member')
            self.assertEqual(F.copy_key(name),'copied_member_sha256')
            self.assertEqual(F.report_key(name),'binary_sha256')
            self.assertEqual(F.binding_hash(name,{'member_sha256':'5'*64}),'5'*64)
            with self.assertRaises((ValueError,KeyError)):F.binding_hash(name,{'probe_sha256':'5'*64})
            with self.assertRaises(ValueError):F.binding_hash(name,{'member_sha256':'5'*64,'probe_sha256':'5'*64})
        self.assertIn(('resolution.test.ts',962),p['graph-resolution-integration']['unsupported_contracts'])
        bad=dict(G.SHARDS);bad['graph-dependencies']=bad['graph-impact']
        with patch.object(G,'SHARDS',bad),self.assertRaises(ValueError):G.profiles()
    def test_native_fallback_absent(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);up=root/'up';up.mkdir();(up/'src').mkdir();native=root/'native';native.mkdir()
            self.assertEqual(F.source_inventory('native',native,up),{'native_source_absent':True})
            (native/'src').symlink_to(up/'src')
            with self.assertRaises(ValueError):F.source_inventory('native',native,up)
    def test_source_audit_tamper_refusal(self):
        with tempfile.TemporaryDirectory() as work:
            up=Path(work);(up/'__tests__').mkdir();(up/'__tests__'/'extraction.test.ts').write_text('unreviewed original')
            with self.assertRaises(ValueError):F.graph_audit('graph-impact',up,Path('/nonexistent/node'))
    def test_scope_report_unchanged(self):
        self.assertTrue(F.needs_source_audit('graph-impact'))
        self.assertTrue(F.needs_source_audit('extract-imports'))
        self.assertFalse(F.needs_source_audit('receiver'))

    def test_actual_sqlite_transport_controls(self):
        node=shutil.which("node")
        self.assertIsNotNone(node)
        self.assertEqual(subprocess.check_output([node,"--version"],text=True).strip(),"v24.24.0")
        with tempfile.TemporaryDirectory() as work:
            root=Path(work)
            shutil.copyfile(F.HERE/"graph_archive_adapter.mjs",root/"adapter.mjs")
            shutil.copyfile(F.V/"resolution_bodies/adapter.mjs",root/"resolution-base.mjs")
            shutil.copyfile(F.HERE/"test_graph_archive_adapter.mjs",root/"test.mjs")
            cp=subprocess.run([node,root/"test.mjs"],cwd=root,env={**os.environ,"TMPDIR":work},capture_output=True,timeout=30)
            self.assertEqual(cp.returncode,0,cp.stderr.decode(errors="replace"))
