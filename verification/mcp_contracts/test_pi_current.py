"""Portable preflight and resource-shape controls. Does not launch vendor clients."""
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

from pi_current import (
    DESCRIPTOR, PI_ENTRY, PI_NAME, PI_VERSION, REMOVED, ROOT,
    check_descriptor, matching_assets, validated_runtime, private_launcher, check_launcher,
)
from client_assets import asset_manifest
from plugin_stdio import launch_binary


class CurrentPiTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name).resolve()
        self.binary = self.root / "codeweave"
        self.node = self.root / "node"
        self.package = self.root / "package"
        self.entry = self.package / PI_ENTRY
        self.manifest = self.package / "package.json"
        self.entry.parent.mkdir(parents=True)
        for file in (self.binary, self.node, self.entry):
            file.write_bytes(file.name.encode())
            file.chmod(0o700)
        self.write_manifest({"name": PI_NAME, "version": PI_VERSION, "bin": {"pi": PI_ENTRY}})
        self.source = self.root / "source"
        self.supplied = self.root / "supplied"
        for name in asset_manifest(ROOT):
            for target in (self.source, self.supplied):
                dest = target / name
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes((ROOT / name).read_bytes())

    def write_manifest(self, value):
        self.manifest.write_text(json.dumps(value))

    def pins(self):
        return {name: hashlib.sha256(path.read_bytes()).hexdigest() for name, path in {
            "binary": self.binary, "node": self.node, "piCli": self.entry,
            "piManifest": self.manifest,
        }.items()}

    def runtime(self, pins):
        return validated_runtime(self.binary, self.node, self.package, pins)

    def test_explicit_regular_runtime_pins(self):
        package, paths = self.runtime(self.pins())
        self.assertEqual(package, self.package)
        self.assertEqual(paths["piCli"], self.entry)
        for key in self.pins():
            wrong = self.pins()
            wrong[key] = "0" * 64
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, "SHA256 mismatch"):
                self.runtime(wrong)
        with self.assertRaisesRegex(ValueError, "four expected"):
            self.runtime({"binary": self.pins()["binary"]})
        with self.assertRaisesRegex(ValueError, "absolute"):
            validated_runtime(Path("codeweave"), self.node, self.package, self.pins())

    def test_malformed_pi_cli_path_even_with_matching_hash(self):
        self.write_manifest({"name": PI_NAME, "version": PI_VERSION, "bin": {"pi": "../node"}})
        with self.assertRaisesRegex(ValueError, "unexpected Pi package"):
            self.runtime(self.pins())

    def test_symlink_pi_entry_refused(self):
        expected = self.pins()
        self.entry.unlink()
        self.entry.symlink_to(self.node)
        with self.assertRaisesRegex(ValueError, "unsafe Pi CLI entry"):
            self.runtime(expected)

    def test_exact_assets_and_no_unlisted_code(self):
        (self.supplied / "plugin/unlisted.js").write_text("not staged")
        files = matching_assets(self.source, self.supplied)
        self.assertEqual(set(files), set(asset_manifest(self.source)))
        self.assertNotIn("plugin/unlisted.js", files)
        (self.supplied / "plugin/pi/index.js").write_text("changed")
        with self.assertRaisesRegex(ValueError, "asset differs"):
            matching_assets(self.source, self.supplied)

    def test_linked_asset_refused(self):
        candidate = self.supplied / "plugin/pi/index.js"
        candidate.unlink()
        candidate.symlink_to(self.source / "plugin/pi/index.js")
        with self.assertRaisesRegex(ValueError, "unsafe client asset"):
            matching_assets(self.source, self.supplied)

    def test_private_alias_binds_renamed_binary_despite_path_decoy(self):
        pinned = self.binary.with_name("renamed-ordinary")
        self.binary.rename(pinned)
        self.binary.write_text("unrelated descriptor name")
        self.binary.chmod(0o700)
        expected = hashlib.sha256(pinned.read_bytes()).hexdigest()
        work = self.root / "private-work"
        work.mkdir()
        alias, path = private_launcher(work, pinned, self.node, expected)
        self.assertEqual(alias.name, "codeweave")
        self.assertEqual(alias.resolve(), pinned)
        self.assertEqual(launch_binary(pinned, alias), alias)
        check_launcher(alias, pinned, path, expected)
        with self.assertRaisesRegex(ValueError, "does not resolve"):
            check_launcher(alias, pinned, str(self.root), expected)
        alias.unlink()
        alias.symlink_to(self.binary)
        with self.assertRaisesRegex(ValueError, "does not resolve"):
            check_launcher(alias, pinned, path, expected)
        with self.assertRaisesRegex(ValueError, "exact requested binary"):
            launch_binary(pinned, alias)

    def test_descriptor_and_removed_state(self):
        good = {"server": DESCRIPTOR, "skill": None}
        check_descriptor(good)
        check_descriptor(REMOVED, removed=True)
        with self.assertRaisesRegex(ValueError, "registration state"):
            check_descriptor(good, removed=True)
        with self.assertRaisesRegex(ValueError, "registration state"):
            check_descriptor({"server": {**DESCRIPTOR, "args": ["other"]}, "skill": None})
        with self.assertRaisesRegex(ValueError, "registration state"):
            check_descriptor({"server": DESCRIPTOR, "skill": {"name": "unexpected"}})


if __name__ == "__main__":
    unittest.main()
