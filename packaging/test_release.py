"""Small synthetic binary headers exercise verification; these are not native builds."""
import gzip
import io
import os
import pathlib
import tarfile
import json
import tempfile
import unittest
from unittest.mock import patch

from client_assets import asset_manifest
from release import TARGETS, CARGO_CATALOG, MAX_MEMBER_BYTES, MAX_TRAILING_PAD, verify_stable_install, architecture, dependency_notices, digest, name, pack, stable_formula, unpack, verify, verify_archive, version_tag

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

    def test_formula_selects_one_exact_architecture_per_native_archive(self):
        rendered = stable_formula(self.tag, self.out)
        branches = (
            ("macos", "arm", "arm64", "aarch64-apple-darwin"),
            ("macos", "intel", "x86_64", "x86_64-apple-darwin"),
            ("linux", "arm", "arm64", "aarch64-unknown-linux-gnu"),
            ("linux", "intel", "x86_64", "x86_64-unknown-linux-gnu"),
        )
        expected = []
        for os_name in ("macos", "linux"):
            expected.append(f"  on_{os_name} do")
            for platform, branch, arch, target in branches:
                if platform != os_name:
                    continue
                archive = name(self.tag, target)
                expected.extend([
                    f"    on_{branch} do",
                    f"      depends_on arch: :{arch}",
                    f'      url "https://github.com/zanedonovan/codeweave/releases/download/{self.tag}/{archive}"',
                    f'      sha256 "{digest(self.out / archive)}"',
                    "    end",
                ])
            expected.extend(["  end", ""])
        header, _, _ = rendered.partition("  STABLE_CLIENT_ASSETS = ")
        self.assertEqual(header[header.index("  on_macos do"):], "\n".join(expected) + "\n")
        self.assertEqual(
            [line for line in rendered.splitlines() if "depends_on arch:" in line],
            [f"      depends_on arch: :{arch}" for _, _, arch, _ in branches],
        )

    def test_formula_requires_verified_hashes_and_exact_stable_asset_manifest(self):
        rendered=stable_formula(self.tag,self.out)
        for target in TARGETS:
            n=name(self.tag,target)
            self.assertIn(f"/download/{self.tag}/{n}",rendered)
            self.assertIn(f'sha256 "{digest(self.out/n)}"',rendered)
        self.assertIn("on_macos",rendered)
        self.assertIn("on_linux",rendered)
        names=next(line for line in rendered.splitlines() if "STABLE_CLIENT_ASSETS = " in line).split(" = ",1)[1]
        self.assertEqual(json.loads(names.removesuffix(".freeze")),asset_manifest(ROOT))
        self.assertIn("unless build.head? || names == STABLE_CLIENT_ASSETS",rendered)
        self.assertIn("(pkgshare/relative.dirname).install source",rendered)
        self.assertIn('pkgshare.install "licenses", "LICENSE"',rendered)
        self.assertIn('assert_predicate pkgshare/"plugin/.mcp.json", :file?',rendered)
        target,asset=self.archive()
        original=asset.read_bytes()
        self.rewrite(asset,change=("plugin/.mcp.json",b"corrupted"))
        with self.assertRaisesRegex(ValueError,"source member differs"):
            stable_formula(self.tag,self.out)
        asset.write_bytes(original)
        asset.with_name(asset.name+".sha256").write_text("invalid")
        with self.assertRaisesRegex(ValueError, "SHA256 mismatch"):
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

    def archive(self):
        target = next(iter(TARGETS))
        return target, self.out / name(self.tag, target)

    def rewrite(self, asset, *, add=None, omit=None, change=None):
        with tarfile.open(asset, "r:gz") as src:
            rows = [(m, src.extractfile(m).read()) for m in src.getmembers()]
        with tarfile.open(asset, "w:gz", format=tarfile.USTAR_FORMAT) as dst:
            for m, content in rows:
                if m.name == omit:
                    continue
                if change and m.name == change[0]:
                    content = change[1]
                    m.size = len(content)
                dst.addfile(m, io.BytesIO(content))
            if add:
                m, content = add
                dst.addfile(m, io.BytesIO(content) if m.isfile() else None)
        asset.with_name(asset.name + ".sha256").write_text(f"{digest(asset)}  {asset.name}\n")

    def test_exact_native_assets_and_unpack(self):
        paths = asset_manifest(ROOT)
        for target in TARGETS:
            asset = self.out / name(self.tag, target)
            with tarfile.open(asset,"r:gz") as tg:
                for path in paths:
                    m = tg.getmember(path)
                    self.assertEqual((m.mode,m.uid,m.gid,m.mtime,m.uname,m.gname),(0o644,0,0,0,"",""))
                    self.assertEqual(tg.extractfile(m).read(),(ROOT/path).read_bytes())
                self.assertEqual(tg.getmember("codeweave").mode,0o755)
            self.assertTrue(set(paths).issubset(verify_archive(asset,target)))
        target,asset = self.archive()
        dest = self.work / "unpacked"
        unpack(self.tag,target,self.out,dest)
        self.assertTrue((dest/"codeweave").is_file())
        self.assertEqual((dest/"codeweave").stat().st_mode & 0o777, 0o755)
        self.assertTrue(set(paths).issubset({p.relative_to(dest).as_posix() for p in dest.rglob("*") if p.is_file()}))
        for path in paths:
            self.assertEqual((dest/path).read_bytes(),(ROOT/path).read_bytes())
        with self.assertRaisesRegex(ValueError,"already exist"):
            unpack(self.tag,target,self.out,dest)
        asset.with_name(asset.name+".sha256").write_text("invalid")
        missing = self.work/"not-created"
        with self.assertRaisesRegex(ValueError,"SHA256 mismatch"):
            unpack(self.tag,target,self.out,missing)
        self.assertFalse(missing.exists())

    def test_recomputed_outer_checksum_cannot_authorize_unsafe_or_extra_members(self):
        target,asset = self.archive()
        old = asset.read_bytes()
        for path,kind,reason in [
            ("plugin/.mcp.json",tarfile.REGTYPE,"duplicate"),
            ("plugin/../private",tarfile.REGTYPE,"unsafe"),
            ("/absolute",tarfile.REGTYPE,"unsafe"),
            ("plugin//extra",tarfile.REGTYPE,"unsafe"),
            ("plugin/readme.MD",tarfile.REGTYPE,"casefold"),
            ("plugin/PI/new.json",tarfile.REGTYPE,"casefold"),
            ("plugin/extra.js",tarfile.REGTYPE,"unexpected"),
            ("licenses/cargo/undeclared/LICENSE",tarfile.REGTYPE,"unexpected"),
            ("plugin/alias",tarfile.SYMTYPE,"unsafe"),
            ("plugin/alias",tarfile.LNKTYPE,"unsafe"),
        ]:
            with self.subTest(path=path,kind=kind):
                asset.write_bytes(old)
                member = tarfile.TarInfo(path)
                member.mode = 0o644
                member.type = kind
                if not member.isfile():member.linkname = "plugin/.mcp.json"
                self.rewrite(asset,add=(member,b""))
                with self.assertRaisesRegex(ValueError,reason):
                    verify(self.tag,self.out)
                dest=self.work/"refused"
                with self.assertRaisesRegex(ValueError,reason):
                    unpack(self.tag,target,self.out,dest)
                self.assertFalse(dest.exists())
        for missing in ("plugin/.mcp.json","LICENSE",CARGO_CATALOG):
            asset.write_bytes(old)
            self.rewrite(asset,omit=missing)
            with self.assertRaises(ValueError):
                verify(self.tag,self.out)
        asset.write_bytes(old)
        self.rewrite(asset,change=("plugin/.mcp.json",b"corrupted"))
        with self.assertRaisesRegex(ValueError,"source member differs"):
            verify(self.tag,self.out)

    def test_cargo_inventory_requires_exact_declared_notice_members(self):
        target,asset = self.archive()
        old=asset.read_bytes()
        catalog=[{"package":"demo","version":"1.0.0","spdx":"MIT","noticeFiles":["LICENSE"]}]
        self.rewrite(asset,change=(CARGO_CATALOG,json.dumps(catalog).encode()))
        with self.assertRaisesRegex(ValueError,"incomplete or unexpected"):
            verify_archive(asset,target)
        member=tarfile.TarInfo("licenses/cargo/demo-1.0.0/LICENSE")
        member.mode=0o644;member.size=3
        self.rewrite(asset,add=(member,b"MIT"))
        self.assertIn(member.name,verify_archive(asset,target))
        asset.write_bytes(old)
        catalog[0]["noticeFiles"]=["../LICENSE"]
        self.rewrite(asset,change=(CARGO_CATALOG,json.dumps(catalog).encode()))
        with self.assertRaisesRegex(ValueError,"unsafe"):
            verify_archive(asset,target)

    def test_physical_ustar_refuses_hidden_extensions_and_trailing_records_before_parse(self):
        target,asset = self.archive()
        original = gzip.decompress(asset.read_bytes())
        with tarfile.open(asset,"r:gz") as tg:
            last = tg.getmembers()[-1]
            end = last.offset_data + ((last.size+511)//512)*512
        member = tarfile.TarInfo("hidden")
        member.mode = 0o644
        # All are genuine physical headers. The declared payload is deliberately
        # not provided: reject their type before attempting a body read or
        # letting tarfile consume pseudo-members as name/metadata extensions.
        extension_types = [tarfile.XHDTYPE, tarfile.XGLTYPE, tarfile.GNUTYPE_LONGNAME,
                           tarfile.GNUTYPE_LONGLINK, tarfile.GNUTYPE_SPARSE]
        bad = []
        for kind in extension_types:
            member.type=kind
            member.size=MAX_MEMBER_BYTES+1
            bad.append((member.tobuf(format=tarfile.USTAR_FORMAT)+bytes(1024),"extended physical"))
        member.type=tarfile.REGTYPE
        member.size=MAX_MEMBER_BYTES+1
        bad.append((member.tobuf(format=tarfile.USTAR_FORMAT)+bytes(1024),"member exceeds budget"))
        member.size=0
        bad.append((original+member.tobuf(format=tarfile.USTAR_FORMAT)+bytes(1024),"trailing physical"))
        bad.append((original+bytes(MAX_TRAILING_PAD+512),"trailing physical"))
        bad.append((original[:end]+bytes(512),"incomplete physical"))
        bad_header=bytearray(original[:512]);bad_header[100]=ord("7")
        bad.append((bytes(bad_header)+original[512:],"header checksum"))
        bad_header=bytearray(original[:512]);bad_header[124:136]=b"0000000000x\0"
        bad_header[148:156]=b"        "
        bad_header[148:156]=f"{sum(bad_header):06o}\0 ".encode("ascii")
        bad.append((bytes(bad_header)+original[512:],"numeric field"))
        for payload, reason in bad:
            with self.subTest(reason=reason):
                asset.write_bytes(gzip.compress(payload,mtime=0))
                asset.with_name(asset.name+".sha256").write_text(f"{digest(asset)}  {asset.name}\n")
                # If physical preflight fails, no logical-parser invocation
                # or staging operation is allowed to see the malicious bytes.
                with patch("release.tarfile.open",side_effect=AssertionError("logical tar parser opened unsafe stream")):
                    with self.assertRaisesRegex(ValueError,reason):
                        verify_archive(asset,target)
                    dest=self.work/"physical-refused"
                    with self.assertRaisesRegex(ValueError,reason):
                        unpack(self.tag,target,self.out,dest)
                    self.assertFalse(dest.exists())

    def test_stable_installed_assets_and_notice_inventory_are_exact(self):
        target,asset=self.archive()
        # Synthetic package staging only, not a Homebrew installation. The
        # stable formula puts codeweave in bin and all other members in pkgshare.
        installed=self.work/"stable-share"
        unpack(self.tag,target,self.out,installed)
        (installed/"codeweave").unlink()
        verify_stable_install(ROOT,installed)
        catalog=installed/CARGO_CATALOG
        original=catalog.read_bytes()
        rows=[{"package":"demo","version":"1.0.0","spdx":"MIT","noticeFiles":["LICENSE"]}]
        catalog.write_text(json.dumps(rows))
        notice=catalog.parent/"demo-1.0.0/LICENSE"
        notice.parent.mkdir()
        with self.assertRaisesRegex(ValueError,"incomplete"):
            verify_stable_install(ROOT,installed)
        notice.write_text("producer notice fixture")
        verify_stable_install(ROOT,installed)
        stale=notice.parent/"EXTRA"
        stale.touch()
        with self.assertRaisesRegex(ValueError,"unexpected"):
            verify_stable_install(ROOT,installed)
        stale.unlink()
        rows[0]["noticeFiles"]=["LICENSE","license"]
        catalog.write_text(json.dumps(rows))
        with self.assertRaisesRegex(ValueError,"casefold"):
            verify_stable_install(ROOT,installed)
        rows[0]["noticeFiles"]=["../LICENSE"]
        catalog.write_text(json.dumps(rows))
        with self.assertRaisesRegex(ValueError,"unsafe"):
            verify_stable_install(ROOT,installed)
        catalog.write_text(json.dumps([{"package":"demo","version":"1.0.0","spdx":"MIT","noticeFiles":["LICENSE"]}]))
        os.link(notice,self.work/"hardlinked-notice")
        with self.assertRaisesRegex(ValueError,"unsafe"):
            verify_stable_install(ROOT,installed)
        (self.work/"hardlinked-notice").unlink()
        notice.unlink();notice.symlink_to(ROOT/"LICENSE")
        with self.assertRaisesRegex(ValueError,"unsafe"):
            verify_stable_install(ROOT,installed)
        notice.unlink();notice.parent.rmdir();catalog.write_bytes(original)
        for name in ("LICENSE", next(p for p in verify_archive(asset,target) if p.startswith("licenses/") and p != CARGO_CATALOG), "plugin/.mcp.json"):
            p=installed/name
            intact=p.read_bytes();p.write_bytes(intact+b"changed")
            with self.assertRaisesRegex(ValueError,"differs from source"):
                verify_stable_install(ROOT,installed)
            p.write_bytes(intact)
        malformed=installed/"plugin/.mcp.json"
        malformed.unlink();malformed.symlink_to(ROOT/"plugin/.mcp.json")
        with self.assertRaisesRegex(ValueError,"unsafe"):
            verify_stable_install(ROOT,installed)
        malformed.unlink();malformed.write_bytes((ROOT/"plugin/.mcp.json").read_bytes())
        verify_stable_install(ROOT,installed)

    def test_ref_and_header_validation(self):
        for bad in ["v0.01.0", "v../path", "main", "v1.0.0-rc1", "v1.0.0;echo"]:
            with self.assertRaises(ValueError):
                version_tag(bad)
        self.assertFalse(architecture(b"\x7fELF", "x86_64-unknown-linux-gnu"))
        with self.assertRaisesRegex(ValueError, "unsupported"):
            name("v1.0.0", "fake")


if __name__ == "__main__":
    unittest.main()
