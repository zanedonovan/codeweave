"""Exact manifest and installed-file controls; not a native Homebrew install."""
import os
import pathlib
import shutil
import tempfile
import unittest
from client_assets import MANIFEST, asset_file, asset_manifest, verify_installed

ROOT = pathlib.Path(__file__).resolve().parents[1]


class AssetsTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        path = pathlib.Path(self.temp.name)
        self.source = path / "source"
        self.installed = path / "share/codeweave"
        self.names = asset_manifest(ROOT)
        for name in self.names:
            for root in (self.source, self.installed):
                p = root / name
                p.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(ROOT / name, p)

    def test_formula_and_head_smoke_use_shared_manifest(self):
        formula = (ROOT/"Formula/codeweave.rb").read_text()
        self.assertIn('manifest = "packaging/client-assets.txt"', formula)
        self.assertIn('assets.each { |relative, source| (pkgshare/relative.dirname).install source }', formula)
        workflow = (ROOT/".github/workflows/release-candidates.yml").read_text()
        self.assertIn('packaging/client_assets.py "$PWD" "$keg/share/codeweave"', workflow)
        self.assertIn('plugin_stdio.py "$keg/bin/codeweave" --plugin "$keg/share/codeweave/plugin"', workflow)

    def test_exact_matching_assets_and_topology(self):
        self.assertEqual(self.names, sorted([
            ".agents/plugins/marketplace.json", "docs/clients.md",
            "docs/service/codeweave.service.example", "docs/service/local.codeweave.plist.example",
            MANIFEST, "plugin/.antigravity-plugin/plugin.json", "plugin/.codex-plugin/plugin.json",
            "plugin/.mcp.json", "plugin/README.md", "plugin/mcp.json", "plugin/mcp_config.json",
            "plugin/pi/README.md", "plugin/pi/index.js", "plugin/pi/package.json", "plugin/plugin.json",
            "plugin/skills/codeweave/SKILL.md",
        ]))
        verify_installed(self.source, self.installed)

    def test_modified_missing_or_unexpected_installed_paths(self):
        item = self.installed / "plugin/.mcp.json"
        data = item.read_bytes()
        item.write_bytes(data+b"x")
        with self.assertRaisesRegex(ValueError, "differs from source"):
            verify_installed(self.source,self.installed)
        item.unlink()
        with self.assertRaisesRegex(ValueError, "incomplete"):
            verify_installed(self.source,self.installed)
        item.write_bytes(data)
        (self.installed/"plugin/extra.js").touch()
        with self.assertRaisesRegex(ValueError, "unexpected"):
            verify_installed(self.source,self.installed)
        (self.installed/"plugin/extra.js").unlink()
        (self.installed/"plugin/unexpected").mkdir()
        with self.assertRaisesRegex(ValueError, "unexpected"):
            verify_installed(self.source,self.installed)

    def test_manifest_validation_before_file_reads(self):
        manifest = self.source / MANIFEST
        for extra in ["plugin/../private", "plugin//private", "plugin/./private", "plugin/", "/etc/private", "plugin/.mcp.json", "plugin\\private"]:
            with self.subTest(extra=extra):
                manifest.write_text("\n".join(sorted([*self.names,extra]))+"\n")
                with self.assertRaises(ValueError):
                    asset_manifest(self.source)
        for extra in ["plugin/readme.MD", "plugin/PI/new.json"]:
            manifest.write_text("\n".join(sorted([*self.names,extra]))+"\n")
            with self.assertRaisesRegex(ValueError,"casefold collision"):
                asset_manifest(self.source)
        manifest.write_text("\n".join(reversed(self.names))+"\n")
        with self.assertRaisesRegex(ValueError,"invalid"):
            asset_manifest(self.source)
        for syntax in ["\n".join(self.names), "\r\n".join(self.names)+"\r\n"]:
            manifest.write_bytes(syntax.encode("ascii"))
            with self.assertRaisesRegex(ValueError,"invalid"):
                asset_manifest(self.source)
        manifest.write_text("\n".join(self.names)+"\n")
        verify_installed(self.source,self.installed)

    def test_symlink_leaf_and_ancestor_refused(self):
        p = self.source/"plugin/.mcp.json"
        p.unlink(); p.symlink_to(ROOT/"plugin/.mcp.json")
        with self.assertRaisesRegex(ValueError,"unsafe"):
            asset_manifest(self.source)
        p.unlink(); shutil.copyfile(ROOT/"plugin/.mcp.json", p)
        plugin = self.source/"plugin"
        plugin.rename(self.source/"moved")
        plugin.symlink_to(self.source/"moved", target_is_directory=True)
        with self.assertRaisesRegex(ValueError,"unsafe"):
            asset_manifest(self.source)
        plugin.unlink();(self.source/"moved").rename(plugin)
        p = self.installed/"plugin/.mcp.json"
        p.unlink();p.symlink_to(ROOT/"plugin/.mcp.json")
        with self.assertRaisesRegex(ValueError,"unsafe"):
            verify_installed(self.source,self.installed)
        with self.assertRaisesRegex(ValueError,"invalid"):
            asset_file(self.source,"plugin/../Cargo.lock")

    def test_hardlinked_source_and_installed_leaf_refused(self):
        for root, check in [(self.source, lambda: asset_manifest(self.source)),
                            (self.installed, lambda: verify_installed(self.source,self.installed))]:
            p = root/"plugin/.mcp.json"
            alias = self.temp.name+"/external-hardlink"
            os.link(p, alias)
            with self.assertRaisesRegex(ValueError,"unsafe"):
                check()
            os.unlink(alias)
        verify_installed(self.source,self.installed)
