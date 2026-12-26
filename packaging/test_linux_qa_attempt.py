import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import linux_qa_attempt as Q
from release import pack, name, verify
from test_release import fixture_header, ROOT


class LinuxQAArchive(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.incoming = self.root / 'incoming'
        self.incoming.mkdir()
        self.src = self.incoming / ('native-linux-qa-2-' + Q.TARGET)
        self.out = self.root / 'verified'
        self.bin = self.root / 'native'
        self.bin.write_bytes(fixture_header(Q.TARGET))
        self.tag = 'v0.1.0'
        self.identity = Q.identity('a'*40, 'b'*40, '12', '2')
        pack(self.tag, Q.TARGET, self.bin, ROOT, self.src)
        Q.produce(self.tag, self.src, self.bin, self.identity, ROOT)

    def reject(self, expected=None):
        with self.assertRaises((ValueError, OSError)):
            Q.collect(self.tag, self.incoming, self.out, expected or self.identity, ROOT)
        self.assertFalse(self.out.exists())

    def test_exact_single_current_archive_never_full_release(self):
        Q.collect(self.tag, self.incoming, self.out, self.identity, ROOT)
        archive = name(self.tag, Q.TARGET)
        self.assertEqual({p.name for p in self.out.iterdir()}, {archive, archive+'.sha256', Q.STAMP, Q.MANIFEST})
        self.assertEqual((self.out / Q.MANIFEST).read_bytes(), Q.manifest_row(self.out / archive))
        self.assertFalse((self.out / 'SHA256SUMS').exists())
        with self.assertRaises(ValueError):
            verify(self.tag, self.out)
        unpacked = self.root / 'unpacked'
        Q.prepare(self.tag, self.out, unpacked, self.identity, ROOT)
        self.assertEqual((unpacked / 'codeweave').read_bytes(), self.bin.read_bytes())

    def test_stale_route_and_stamp_mismatch(self):
        for field, value in [('commit', 'c'*40), ('tree', 'd'*40), ('run_id','13'), ('run_attempt','3')]:
            with self.subTest(field=field):
                self.reject(self.identity | {field:value})
        stamp = self.src / Q.STAMP
        original = stamp.read_bytes()
        for field in ('archive_sha256','member_sha256','sidecar_sha256'):
            data = json.loads(original)
            data[field] = '0'*64
            stamp.write_text(json.dumps(data))
            self.reject()
        stamp.write_bytes(original)
        stamp.write_text(original.decode().rstrip()[:-1] + ',"scope":"linux-reference-qa-only"}')
        self.reject()

    def test_extra_missing_symlink_and_tampered_sidecar(self):
        extra = self.src / 'SHA256SUMS'
        extra.write_text('not a release')
        self.reject(); extra.unlink()
        side = self.src / (name(self.tag,Q.TARGET)+'.sha256')
        saved = side.read_bytes()
        side.unlink(); self.reject()
        target = self.root / 'sidecar'; target.write_bytes(saved)
        side.symlink_to(target); self.reject(); side.unlink()
        side.write_bytes(b'0'*64+b'  wrong.tar.gz\n'); self.reject()

    def test_consumer_manifest_refusal_leaves_no_executable(self):
        Q.collect(self.tag, self.incoming, self.out, self.identity, ROOT)
        manifest = self.out / Q.MANIFEST
        saved = manifest.read_bytes()
        stage = self.root/'unpacked'
        for data in (b'', saved+saved, b'0'*64+b'  different.tar.gz\n'):
            manifest.write_bytes(data)
            with self.assertRaises(ValueError):
                Q.prepare(self.tag,self.out,stage,self.identity,ROOT)
            self.assertFalse(stage.exists())

    def test_cargo_hardlink_requires_fresh_producer_copy(self):
        (self.src/Q.STAMP).unlink()
        alias=self.root/'cargo-deps-entry';alias.hardlink_to(self.bin)
        with self.assertRaisesRegex(ValueError,'single-link regular QA artifact'):
            Q.produce(self.tag,self.src,self.bin,self.identity,ROOT)
        self.assertFalse((self.src/Q.STAMP).exists())
        snapshot=self.root/'snapshot';snapshot.write_bytes(self.bin.read_bytes())
        self.assertEqual(snapshot.stat().st_nlink,1)
        Q.produce(self.tag,self.src,snapshot,self.identity,ROOT)
        Q.collect(self.tag,self.incoming,self.out,self.identity,ROOT)

    def test_hardlink_and_ancestor_alias_refused(self):
        stamp = self.src / Q.STAMP
        alias = self.root / 'alias-stamp'
        os.link(stamp, alias)
        self.reject()
        alias.unlink()
        indirect = self.root / 'alias-incoming'
        indirect.symlink_to(self.incoming, target_is_directory=True)
        with self.assertRaises(ValueError):
            Q.collect(self.tag, indirect, self.out, self.identity, ROOT)
        self.assertFalse(self.out.exists())

    def test_replacement_during_open_refused(self):
        stamp = self.src / Q.STAMP
        raw = stamp.read_bytes()
        moved = stamp.with_name('old-producer.json')
        orig_open = os.open
        def swapped(path, flags, *args, **kwargs):
            if Path(path) == stamp:
                stamp.rename(moved)
                stamp.write_bytes(raw)
            return orig_open(path, flags, *args, **kwargs)
        with patch.object(Q.os, 'open', side_effect=swapped):
            with self.assertRaises(ValueError):
                Q.small_bytes(stamp)

    def test_canonicalize_temporary_parent_for_ordinary_test_fixture(self):
        alias = self.root / 'alias-parent'
        alias.symlink_to(self.root, target_is_directory=True)
        self.assertEqual((alias / 'incoming').resolve(),self.incoming)
        Q.collect(self.tag,(alias/'incoming').resolve(),(alias/'verified').resolve(),self.identity,ROOT)
        self.assertTrue((self.out / Q.MANIFEST).is_file())

    def test_producer_route_requires_explicit_push(self):
        for event, ref in [('workflow_dispatch','refs/heads/qa/reference-linux-ok'),
                           ('push','refs/tags/v1.2.3'), ('push','refs/heads/qa/reference-standard'),
                           ('push','refs/heads/qa/reference-linux-ok/nested')]:
            with self.subTest(event=event,ref=ref), patch.dict('os.environ',{'GITHUB_EVENT_NAME':event,'GITHUB_REF':ref}), self.assertRaises(ValueError):
                Q.context(ROOT)
