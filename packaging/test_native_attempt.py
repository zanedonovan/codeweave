from pathlib import Path
import tempfile
import unittest

from native_attempt import collect
from release import TARGETS, name, pack, verify
from test_native_lanes import CANDIDATE, job
from test_release import fixture_header, ROOT


class NativeAttempt(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        self.src, self.out = root / "incoming", root / "verified"
        self.src.mkdir()
        self.tag = "v0.1.0"
        for t in TARGETS:
            binary = root / "codeweave"
            binary.write_bytes(fixture_header(t))
            pack(self.tag, t, binary, ROOT, self.src / f"native-2-{t}")

    def check_rejected(self, attempt="2"):
        with self.assertRaises(ValueError):
            collect(self.tag, attempt, self.src, self.out)
        self.assertFalse(self.out.exists())

    def test_exact_attempt_only(self):
        for attempt in ("1", "02", "-1", "../2"):
            self.check_rejected(attempt)
        collect(self.tag, "2", self.src, self.out)
        self.assertEqual(verify(self.tag, self.out), (self.out / "SHA256SUMS").read_text())

    def test_stale_extra_and_misrouted(self):
        t = next(iter(TARGETS)); d = self.src / f"native-2-{t}"
        old = d.with_name("native-1-" + t); d.rename(old)
        self.check_rejected(); old.rename(d)
        marker = self.src / "native-2-extra"; marker.mkdir()
        self.check_rejected(); marker.rmdir()
        p = d / name(self.tag, t)
        p.rename(next(x for x in self.src.iterdir() if x != d) / p.name)
        self.check_rejected()

    def test_consumer_chain(self):
        attempt = '${{ github.run_attempt }}'
        self.assertIn('name: native-'+attempt+'-${{ matrix.target }}', job(CANDIDATE,'native'))
        block = job(CANDIDATE,'verify')
        self.assertIn('pattern: native-'+attempt+'-*', block)
        self.assertIn('merge-multiple: false', block)
        self.assertIn('native_attempt.py "$tag" "$GITHUB_RUN_ATTEMPT"', block)
        for j in ('verify','source-truth','whole-bodies','full-local-parity','draft'):
            self.assertIn('name: verified-native-candidates-'+attempt+'\n', job(CANDIDATE,j))
        self.assertNotIn('name: verified-native-candidates\n', CANDIDATE)
