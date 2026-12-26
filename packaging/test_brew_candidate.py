"""Synthetic custody/receipt tests only; no Homebrew install or native execution."""
import pathlib
import tempfile
import unittest
from unittest.mock import patch
import shutil

import brew_candidate as B
import release as R
from test_release import fixture_header


class PackagedBrewCandidate(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = pathlib.Path(work.name).resolve()
        self.dist = self.root / "dist with spaces"
        self.tag = "v0.1.0"
        self.binary = self.root / "synthetic-header"
        self.identity = B.identity("a"*40, "b"*40, "99", "2",
                                   "refs/heads/qa/binaries-brew-candidate")
        crate=self.root/"synthetic-notice"
        crate.mkdir()
        (crate/"LICENSE").write_text("notice fixture")
        metadata={"packages":[{"name":"fixture","version":"0.1.0","manifest_path":str(crate/"Cargo.toml"),
                               "license":"MIT","license_file":"LICENSE"}]}
        for target in R.TARGETS:
            self.binary.write_bytes(fixture_header(target))
            R.pack(self.tag, target, self.binary, R.ROOT, self.dist, metadata)
        (self.dist/"SHA256SUMS").write_text(R.verify(self.tag, self.dist))
        self.target = "x86_64-unknown-linux-gnu"
        self.stamp_path = self.root/"candidate.json"

    def stamp(self):
        stamp, canonical = B.build_stamp(self.tag,self.dist,self.identity)
        self.stamp_path.write_bytes(B.encode(stamp))
        return stamp, canonical

    def test_exact_localization_and_candidate_installed_inventory(self):
        stamp, canonical = self.stamp()
        local = B.rewrite_formula(canonical,self.tag,self.dist,stamp)
        reverse = local
        for target in R.TARGETS:
            name = R.name(self.tag,target)
            uri = (self.dist/name).as_uri()
            self.assertIn(b'%20',uri.encode())
            self.assertEqual(local.count(uri.encode()),1)
            old = f"https://github.com/{B.REPO}/releases/download/{self.tag}/{name}"
            reverse = reverse.replace(uri.encode(),old.encode())
            self.assertIn(stamp["archives"][target]["archive_sha256"].encode(),local)
        self.assertEqual(reverse,canonical)
        self.assertIn(b'https://github.com/zanedonovan/codeweave.git", branch: "main"',local)
        out = self.root/"prepared"
        with patch.object(B.platform,"system",return_value="Linux"), patch.object(B.platform,"machine",return_value="x86_64"):
            B.prepare(self.tag,self.dist,self.stamp_path,self.target,out,self.identity)
            # Simulated installed layout only for verifier tests. Fake headers
            # must never be executed or counted as a real Brew installation.
            unpacked = self.root/"unpacked"
            R.unpack(self.tag,self.target,self.dist,unpacked)
            keg = self.root/self.tag[1:]
            (keg/"bin").mkdir(parents=True)
            shutil.copy2(unpacked/"codeweave",keg/"bin/codeweave")
            (keg/"bin/spannercg").symlink_to("codeweave")
            scope = keg/"share/codeweave"
            scope.mkdir(parents=True)
            # Exclude only the top-level executable already installed in bin.
            # In particular, plugin/skills/codeweave/SKILL.md is an actual
            # required client asset; recursive basename filtering removes it.
            for member in unpacked.iterdir():
                if member.name == "codeweave":
                    continue
                destination = scope/member.name
                if member.is_dir():
                    shutil.copytree(member, destination)
                else:
                    shutil.copy2(member, destination)
            for relative in R.asset_manifest(R.ROOT):
                self.assertEqual((scope/relative).read_bytes(), (unpacked/relative).read_bytes(), relative)
            actual = B.installed_facts(self.tag,self.dist,self.stamp_path,self.target,out,keg,self.identity)
            self.assertEqual(actual["installed_executable"],stamp["archives"][self.target]["executable"])
            self.assertEqual(actual["installed_alias"],"codeweave")
            installed_alias=keg/"bin/spannercg"
            installed_alias.unlink()
            installed_alias.symlink_to(str(unpacked/"codeweave"))
            with self.assertRaisesRegex(ValueError,"compatibility link"):
                B.installed_facts(self.tag,self.dist,self.stamp_path,self.target,out,keg,self.identity)
            installed_alias.unlink()
            installed_alias.symlink_to("codeweave")
            # The normal stable verifier checks Cargo notice inventory;
            # this stronger evidence also checks each actual archive byte.
            notice=scope/"licenses/cargo/fixture-0.1.0/LICENSE"
            notice.write_text("changed notice")
            with self.assertRaisesRegex(ValueError,"asset/notice bytes differ"):
                B.installed_facts(self.tag,self.dist,self.stamp_path,self.target,out,keg,self.identity)
            notice.write_text("notice fixture")
            # Rewriting the actual binary member cannot qualify either.
            binary=keg/"bin/codeweave"
            binary.write_bytes(binary.read_bytes()+b"changed")
            with self.assertRaisesRegex(ValueError,"installed executable differs"):
                B.installed_facts(self.tag,self.dist,self.stamp_path,self.target,out,keg,self.identity)

    def test_attempt_route_host_and_bound_stamp_are_independent(self):
        self.stamp()
        with self.assertRaisesRegex(ValueError,"identity"):
            B.identity("a"*40,"b"*40,"99","2","refs/heads/main")
        with self.assertRaisesRegex(ValueError,"stamp/attempt"):
            B.bound(self.tag,self.dist,self.stamp_path,dict(self.identity,run_attempt="3"))
        with patch.object(B.platform,"system",return_value="Darwin"), patch.object(B.platform,"machine",return_value="x86_64"):
            with self.assertRaisesRegex(ValueError,"host"):
                B.prepare(self.tag,self.dist,self.stamp_path,self.target,self.root/"wrong",self.identity)
        self.assertFalse((self.root/"wrong").exists())

    def test_exact_complete_verified_set_and_architecture(self):
        first,second=list(R.TARGETS)[:2]
        a=self.dist/R.name(self.tag,first)
        b=self.dist/R.name(self.tag,second)
        sidecar=b.with_name(b.name+".sha256")
        previous=sidecar.read_bytes()
        sidecar.unlink()
        with self.assertRaisesRegex(ValueError,"complete verified four-archive"):
            self.stamp()
        sidecar.write_bytes(b"0"*64+previous[64:])
        with self.assertRaises(ValueError):
            self.stamp()
        sidecar.write_bytes(previous)
        b.write_bytes(a.read_bytes())
        sidecar.write_text(R.digest(b)+"  "+b.name+"\n")
        rows=[f"{R.digest(self.dist/name)}  {name}\n" for name in sorted(R.name(self.tag,t) for t in R.TARGETS)]
        (self.dist/"SHA256SUMS").write_text("".join(rows))
        with self.assertRaisesRegex(ValueError,"wrong architecture"):
            self.stamp()

    def test_noncanonical_or_linked_artifacts_refuse(self):
        alias=self.root/"alias"
        alias.symlink_to(self.dist)
        with self.assertRaisesRegex(ValueError,"canonical"):
            B.build_stamp(self.tag,alias,self.identity)
        asset=self.dist/R.name(self.tag,self.target)
        other=self.root/"outside-link"
        other.hardlink_to(asset)
        with self.assertRaisesRegex(ValueError,"single-link"):
            self.stamp()
        other.unlink()
        previous=asset.read_bytes()
        asset.unlink()
        other.write_bytes(previous)
        asset.symlink_to(other)
        with self.assertRaisesRegex(ValueError,"canonical"):
            self.stamp()

    def test_changed_archive_refuses_rewrite_even_at_same_size(self):
        stamp,canonical=self.stamp()
        path=self.dist/R.name(self.tag,self.target)
        b=path.read_bytes()
        path.write_bytes(b[:-1]+bytes([b[-1]^1]))
        self.assertEqual(path.stat().st_size,len(b))
        with self.assertRaisesRegex(ValueError,"archive changed before local formula rewrite"):
            B.rewrite_formula(canonical,self.tag,self.dist,stamp)

    def test_exact_url_and_hash_line_and_no_existing_local_url(self):
        stamp,canonical=self.stamp()
        asset=self.dist/R.name(self.tag,self.target)
        original=f'      url "https://github.com/{B.REPO}/releases/download/{self.tag}/{asset.name}"\n'.encode()
        digest=stamp["archives"][self.target]["archive_sha256"]
        for malformed in (canonical.replace(original,b"",1),
                          canonical.replace(original,original+original,1),
                          canonical.replace(digest.encode(),b"0"*64,1),
                          canonical+f'      url "{asset.as_uri()}"\n'.encode()):
            # Even a recomputed formula digest cannot authorize an arbitrary
            # rewrite shape; actual preparation separately rerenders the formula.
            with self.subTest(malformed=malformed[-100:]),self.assertRaises(ValueError):
                B.rewrite_formula(malformed,self.tag,self.dist,dict(stamp,canonical_formula_sha256=B.sha(malformed)))
