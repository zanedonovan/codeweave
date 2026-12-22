"""Small synthetic binary headers exercise verification; these are not native builds."""
import pathlib
import json
import tempfile
import unittest

from release import TARGETS, architecture, dependency_notices, digest, name, pack, stable_formula, verify, version_tag

ROOT = pathlib.Path(__file__).resolve().parents[1]


def fixture_header(target):
    os_name, cpu = TARGETS[target]
    if os_name == "darwin":
        return b"\xcf\xfa\xed\xfe" + cpu.to_bytes(4, "little") + bytes(32)
    return b"\x7fELF\x02\x01" + bytes(12) + cpu.to_bytes(2, "little") + bytes(12)


class ReleaseTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.work = pathlib.Path(self.temp.name)
        self.out = self.work / "dist"
        self.tag = "v0.1.0"
        self.binary = self.work / "codeweave"
        for target in TARGETS:
            self.binary.write_bytes(fixture_header(target))
            pack(self.tag, target, self.binary, ROOT, self.out)

    def test_complete_native_mapping(self):
        manifest = verify(self.tag, self.out)
        self.assertEqual(len(manifest.splitlines()), 4)
        for t in TARGETS:
            n = name(self.tag, t)
            self.assertIn(f"{digest(self.out/n)}  {n}\n", manifest)

    def test_wrong_digest_missing_and_extra(self):
        checksum = next(self.out.glob("*.sha256"))
        old = checksum.read_text()
        checksum.write_text("0" * 64 + old[64:])
        with self.assertRaisesRegex(ValueError, "SHA256 mismatch"):
            verify(self.tag, self.out)
        checksum.unlink()
        with self.assertRaisesRegex(ValueError, "exactly four"):
            verify(self.tag, self.out)
        checksum.write_text(old)
        (self.out / "unknown").touch()
        with self.assertRaisesRegex(ValueError, "exactly four"):
            verify(self.tag, self.out)

    def test_cannot_relabel_binary_by_recomputing_checksum(self):
        a,b = list(TARGETS)[:2]
        asset = self.out / name(self.tag, b)
        asset.write_bytes((self.out / name(self.tag, a)).read_bytes())
        asset.with_name(asset.name + ".sha256").write_text(f"{digest(asset)}  {asset.name}\n")
        with self.assertRaisesRegex(ValueError, "wrong architecture"):
            verify(self.tag, self.out)
        with self.assertRaisesRegex(ValueError, "does not match"):
            pack(self.tag, b, self.binary, ROOT, self.out)

    def test_formula_requires_actual_verified_hashes(self):
        rendered=stable_formula(self.tag,self.out)
        for target in TARGETS:
            n=name(self.tag,target)
            self.assertIn(f"/download/{self.tag}/{n}",rendered)
            self.assertIn(f'sha256 "{digest(self.out/n)}"',rendered)
        self.assertIn("on_macos",rendered)
        self.assertIn("on_linux",rendered)
        next(self.out.glob("*.sha256")).write_text("invalid")
        with self.assertRaises(ValueError):
            stable_formula(self.tag,self.out)

    def test_notice_inventory_retains_text_and_does_not_follow_links(self):
        crate=self.work/"crate";crate.mkdir()
        (crate/"LICENSE-MIT").write_text("notice fixture")
        (crate/"LICENSE-LINK").symlink_to(ROOT/"Cargo.lock")
        manifest=crate/"Cargo.toml"
        metadata={"packages":[{"name":"demo","version":"1.0.0","manifest_path":str(manifest),
                              "license":"MIT","license_file":"../../not-this"}]}
        out=self.work/"licenses"
        dependency_notices(metadata,out)
        self.assertEqual((out/"demo-1.0.0/LICENSE-MIT").read_text(),"notice fixture")
        self.assertFalse((out/"demo-1.0.0/LICENSE-LINK").exists())
        self.assertEqual(json.loads((out/"dependencies.json").read_text())[0]["noticeFiles"],["LICENSE-MIT"])

    def test_published_assets_need_only_the_public_manifest(self):
        expected=verify(self.tag,self.out)
        published=self.out/"SHA256SUMS";published.write_text(expected)
        self.assertEqual(verify(self.tag,self.out),expected)
        for f in self.out.glob("*.sha256"): f.unlink()
        self.assertEqual(verify(self.tag,self.out),expected)
        self.assertIn("Codeweave < Formula",stable_formula(self.tag,self.out))
        published.write_text(expected.replace("a","b",1))
        with self.assertRaisesRegex(ValueError,"published SHA256SUMS"):
            verify(self.tag,self.out)

    def test_ref_and_header_validation(self):
        for bad in ["v0.01.0", "v../path", "main", "v1.0.0-rc1", "v1.0.0;echo"]:
            with self.assertRaises(ValueError):
                version_tag(bad)
        self.assertFalse(architecture(b"\x7fELF", "x86_64-unknown-linux-gnu"))
        with self.assertRaisesRegex(ValueError, "unsupported"):
            name("v1.0.0", "fake")


if __name__ == "__main__":
    unittest.main()
