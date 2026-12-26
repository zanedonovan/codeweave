"""Portable fail-closed descriptor and exact fixture binary custody; no child execution."""
import hashlib
import json
import os
from pathlib import Path
import tempfile
import unittest

from descriptor_lifecycle import CLIENTS, REPO, copy_binary, descriptor, managed_entry


@unittest.skipUnless(os.name == "posix", "Unix physical fixture paths")
class DescriptorBoundary(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name).resolve()
        source = self.root / "source"
        source.write_bytes(b"synthetic executable bytes, never invoked")
        self.sha = hashlib.sha256(source.read_bytes()).hexdigest()
        self.binary = self.root / "installed codeweave"
        copy_binary(source, self.binary, self.sha)
        self.db = self.root / "graph db.sqlite"
        self.entry = {
            "command": str(self.binary),
            "args": ["--db", str(self.db), "--repo", REPO, "serve", "--mcp"],
        }

    def config(self, client, entry=None):
        target = self.root / CLIENTS[client]
        target.parent.mkdir(parents=True, exist_ok=True)
        if client == "codex":
            text = "[fixture]\nmarker = 'inert'\n"
            if entry is not None:
                text += "[mcp_servers.codeweave]\n"
                for k, v in entry.items():
                    text += k + " = " + json.dumps(v) + "\n"
        else:
            doc = {"fixture": {"marker": "inert"}}
            if entry is not None:
                doc["mcpServers"] = {"codeweave": entry}
            text = json.dumps(doc)
        target.write_text(text)
        return target

    def select(self, path, client, expected=None):
        return descriptor(path, client, self.binary, self.db, REPO, expected or self.sha)

    def test_exact_formats_keep_paths_and_arguments(self):
        for client in CLIENTS:
            p = self.config(client, self.entry)
            self.assertEqual(self.select(p, client), [self.entry["command"], *self.entry["args"]])
            self.assertEqual(managed_entry(p, client), self.entry)

    def test_refuse_absent_and_unapproved_launch_shapes(self):
        for client in CLIENTS:
            for changed in (
                None,
                {**self.entry, "command": "/not-an-approved-executable"},
                {**self.entry, "args": ["--db", str(self.root / "other"), *self.entry["args"][2:]]},
                {**self.entry, "args": [*self.entry["args"][:3], "foreign", *self.entry["args"][4:]]},
                {**self.entry, "args": [*self.entry["args"], "--tools", "all"]},
                {**self.entry, "env": "unreviewed"},
            ):
                p = self.config(client, changed)
                with self.assertRaisesRegex(ValueError, "unexpected or absent managed launcher"):
                    self.select(p, client)

    def test_refuse_duplicate_config_keys_and_nonregular_config_leaf(self):
        for client in CLIENTS:
            p = self.config(client, self.entry)
            before = p.read_text()
            if client == "codex":
                p.write_text(before + 'command = "duplicate"\n')
            else:
                p.write_text('{"mcpServers":{},"mcpServers":{}}')
            with self.assertRaises(ValueError):
                self.select(p, client)
            p.write_text(before)
            peer = self.root / (client + ".peer")
            p.rename(peer)
            p.symlink_to(peer)
            with self.assertRaises(OSError):
                self.select(p, client)
            p.unlink()
            os.link(peer, p)
            with self.assertRaisesRegex(ValueError, "unsafe held file"):
                self.select(p, client)

    def test_refuse_wrong_binary_hash_or_replaced_private_binary(self):
        p = self.config("pi", self.entry)
        with self.assertRaisesRegex(ValueError, "verified binary changed"):
            self.select(p, "pi", "0" * 64)
        self.binary.write_bytes(b"replacement")
        with self.assertRaisesRegex(ValueError, "verified binary changed"):
            self.select(p, "pi")
        self.binary.unlink()
        self.binary.symlink_to(self.root / "source")
        with self.assertRaises(OSError):
            self.select(p, "pi")

    def test_reject_mismatched_copied_source(self):
        with self.assertRaisesRegex(ValueError, "wrong binary bytes"):
            copy_binary(self.root / "source", self.root / "bad", "0" * 64)


if __name__ == "__main__":
    unittest.main()
