"""Adversarial dependency custody tests; all downloads are local stubs."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import fetch_scala_compilers as F


REAL_TOOL, REAL_JARS = F.TOOL, F.JARS


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


class ScalaCompilerInputs(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name).resolve()
        self.tool = self.root / "manifest"
        self.tool.mkdir()
        self.contents = {f"fake-{i}.jar": f"fixture jar {i}".encode() for i in range(11)}
        self.manifest = [
            {"file": name, "sha256": sha(raw),
             "url": F.MAVEN + "/maven2/org/fixture/compiler/1/" + name}
            for name, raw in self.contents.items()
        ]
        encoded = json.dumps(self.manifest).encode()
        (self.tool / "compiler-jars.json").write_bytes(encoded)
        a = patch.object(F, "TOOL", self.tool)
        b = patch.object(F, "JARS", sha(encoded))
        a.start()
        b.start()
        self.addCleanup(a.stop)
        self.addCleanup(b.stop)

    def cache(self, name="cache"):
        path = self.root / name
        path.mkdir()
        for jar, raw in self.contents.items():
            (path / jar).write_bytes(raw)
        return path

    def assert_no_output(self, out):
        self.assertFalse(out.exists() or out.is_symlink())
        self.assertEqual(list(self.root.glob(".scala-compilers-*")), [])

    def response(self, command, **kwargs):
        self.assertEqual(command[:2], ["curl", "--disable"])
        self.assertNotIn("--location", command)
        self.assertNotIn("-L", command)
        for flag, value in (("--proto", "=https"), ("--connect-timeout", "15"),
                            ("--max-time", "90"), ("--retry", "4"),
                            ("--retry-max-time", "240"),
                            ("--max-filesize", str(F.MAX_JAR_BYTES)),
                            ("--write-out", "%{http_code}")):
            self.assertEqual(command[command.index(flag)+1], value)
        self.assertIn("--fail", command)
        self.assertNotIn("--retry-all-errors", command)
        self.assertEqual(kwargs, {"check": True, "stdout": subprocess.PIPE, "timeout": 360})
        dest = Path(command[command.index("--output")+1])
        self.assertEqual(command[-1], F.MAVEN + "/maven2/org/fixture/compiler/1/" + dest.name)
        self.assertFalse(dest.exists() or dest.is_symlink())
        dest.write_bytes(self.contents[dest.name])
        return subprocess.CompletedProcess(command, 0, stdout=b"200")

    def test_real_pinned_manifest_is_exact_eleven_official_inputs(self):
        with patch.object(F, "TOOL", REAL_TOOL), patch.object(F, "JARS", REAL_JARS):
            manifest = F.entries()
        self.assertEqual(len(manifest), 11)
        self.assertEqual(len({entry["file"] for entry in manifest}), 11)
        self.assertEqual(REAL_JARS, "5602f0a18471665d95b26f9cea61298fadba12c1f3dec09655a3073e020a0f81")
        self.assertTrue(all(entry["url"].startswith(F.MAVEN + "/maven2/org/") for entry in manifest))

    def test_official_miss_download_is_atomic_and_bounded(self):
        out = self.root / "fresh"
        with patch.object(F.subprocess, "run", side_effect=self.response) as stub:
            F.fetch(out)
        self.assertEqual(stub.call_count, 11)
        F.verify(out)
        self.assertEqual({p.name:p.read_bytes() for p in out.iterdir()}, self.contents)
        self.assertEqual(list(self.root.glob(".scala-compilers-*")), [])

    def test_exact_cache_copy_never_fetches_and_has_distinct_single_link_files(self):
        cache = self.cache()
        out = self.root / "fresh"
        with patch.object(F.subprocess, "run") as forbidden:
            F.copy_from(cache, out)
            F.verify(out)
        forbidden.assert_not_called()
        for name, raw in self.contents.items():
            src, dst = cache / name, out / name
            self.assertEqual(src.read_bytes(), raw)
            self.assertEqual(dst.read_bytes(), raw)
            self.assertNotEqual(src.stat().st_ino, dst.stat().st_ino)
            self.assertEqual(src.stat().st_nlink, 1)
            self.assertEqual(dst.stat().st_nlink, 1)

    def test_invalid_cache_never_falls_back_to_download_or_leaves_partial_output(self):
        name = next(iter(self.contents))
        for mode in ("missing", "extra", "wrong-bytes", "symlink", "hardlink",
                     "directory", "fifo", "empty", "oversized"):
            with self.subTest(mode=mode):
                cache = self.cache("cache-" + mode)
                jar = cache / name
                if mode == "missing":
                    jar.unlink()
                elif mode == "extra":
                    (cache / "receipt.json").write_bytes(b"not a dependency")
                elif mode == "wrong-bytes":
                    jar.write_bytes(b"wrong")
                elif mode in ("symlink", "hardlink"):
                    alias = self.root / ("alias-" + mode)
                    alias.write_bytes(self.contents[name])
                    jar.unlink()
                    if mode == "symlink":
                        jar.symlink_to(alias)
                    else:
                        os.link(alias, jar)
                elif mode == "directory":
                    jar.unlink()
                    jar.mkdir()
                elif mode == "fifo":
                    jar.unlink()
                    os.mkfifo(jar)
                elif mode == "empty":
                    jar.write_bytes(b"")
                else:
                    with jar.open("wb") as stream:
                        stream.truncate(F.MAX_JAR_BYTES + 1)
                out = self.root / ("out-" + mode)
                with patch.object(F.subprocess, "run") as forbidden, self.assertRaises((ValueError, OSError)):
                    F.copy_from(cache, out)
                forbidden.assert_not_called()
                self.assert_no_output(out)

    def test_manifest_digest_schema_and_official_url_fail_closed_before_download(self):
        manifest_path = self.tool / "compiler-jars.json"
        manifest_path.write_bytes(b"changed")
        with self.assertRaises(ValueError):
            F.entries()
        for fault in ("count", "duplicate-file", "wrong-sha", "path-traversal", "foreign-host",
                      "credential", "query", "fragment", "wrong-basename", "duplicate-field"):
            items = [dict(entry) for entry in self.manifest]
            row = items[0]
            if fault == "count":
                items.pop()
            elif fault == "duplicate-file":
                items[1] = dict(row)
            elif fault == "wrong-sha":
                row["sha256"] = "0"
            elif fault == "path-traversal":
                row["url"] = row["url"].replace("/fixture/", "/../fixture/")
            elif fault == "foreign-host":
                row["url"] = row["url"].replace("repo.maven.apache.org", "example.invalid")
            elif fault == "credential":
                row["url"] = row["url"].replace("https://", "https://user@")
            elif fault == "query":
                row["url"] += "?q=x"
            elif fault == "fragment":
                row["url"] += "#other"
            elif fault == "wrong-basename":
                row["url"] = row["url"].replace(row["file"], "other.jar")
            encoded = json.dumps(items).encode()
            if fault == "duplicate-field":
                encoded = encoded.replace(b'{"file":', b'{"file":"earlier.jar","file":', 1)
            manifest_path.write_bytes(encoded)
            with (self.subTest(fault=fault), patch.object(F, "JARS", sha(encoded)),
                  patch.object(F.subprocess, "run") as forbidden, self.assertRaises(ValueError)):
                F.fetch(self.root / "out")
            forbidden.assert_not_called()
            self.assert_no_output(self.root / "out")

    def test_download_errors_redirect_and_digest_mismatch_clean_staging(self):
        first = next(iter(self.contents))
        for fault in ("curl-failed", "timeout", "redirect", "digest"):
            with self.subTest(fault=fault):
                def response(command, **kwargs):
                    result = self.response(command, **kwargs)
                    dest = Path(command[command.index("--output")+1])
                    # Several complete earlier jars may exist in staging.
                    if dest.name != first and dest.name.endswith("3.jar"):
                        if fault == "curl-failed":
                            raise subprocess.CalledProcessError(22, command)
                        if fault == "timeout":
                            raise subprocess.TimeoutExpired(command, kwargs["timeout"])
                        if fault == "redirect":
                            return subprocess.CompletedProcess(command, 0, stdout=b"302")
                        dest.write_bytes(b"wrong")
                    return result
                out = self.root / ("out-" + fault)
                with (patch.object(F.subprocess, "run", side_effect=response),
                      self.assertRaises((ValueError, subprocess.SubprocessError))):
                    F.fetch(out)
                self.assert_no_output(out)

    def test_held_cache_root_and_ancestor_substitution_refuse_even_exact_bytes(self):
        for fault in ("root", "ancestor"):
            with self.subTest(fault=fault):
                cache = self.cache("input-" + fault)
                if fault == "ancestor":
                    enclosing = self.root / "enclosing"
                    enclosing.mkdir()
                    cache = cache.rename(enclosing / "cache")
                else:
                    enclosing = cache
                old = self.root / ("moved-" + fault)
                out = self.root / ("output-" + fault)
                read = F.checked_bytes
                fired = False

                def read_and_substitute(directory, name, expected, limit):
                    nonlocal fired
                    if directory.path == cache and not fired:
                        fired = True
                        enclosing.rename(old)
                        if fault == "ancestor":
                            enclosing.symlink_to(old, target_is_directory=True)
                        else:
                            # A new equally valid inventory must not be mixed with the held one.
                            self.cache(enclosing.name)
                    return read(directory, name, expected, limit)

                with (patch.object(F, "checked_bytes", side_effect=read_and_substitute),
                      patch.object(F.subprocess, "run") as forbidden,
                      self.assertRaises((ValueError, OSError))):
                    F.copy_from(cache, out)
                self.assertTrue(fired)
                forbidden.assert_not_called()
                self.assert_no_output(out)

    def test_child_open_uses_held_directory_even_when_root_is_replaced(self):
        cache = self.cache()
        old = self.root / "old-cache"
        out = self.root / "output"
        first = next(iter(self.contents))
        real_open = os.open
        source_inode = cache.stat().st_ino
        fired = []

        def root_race(path, flags, *args, **kwargs):
            if path == first and kwargs.get("dir_fd") is not None and not fired:
                fd = kwargs["dir_fd"]
                if os.fstat(fd).st_ino == source_inode:
                    cache.rename(old)
                    self.cache(cache.name)
                    # The child open must still reference the original held directory.
                    result = real_open(path, flags, *args, **kwargs)
                    fired.append(os.fstat(result).st_ino)
                    return result
            return real_open(path, flags, *args, **kwargs)

        with (patch.object(F.os, "open", side_effect=root_race),
              self.assertRaises((ValueError, OSError))):
            F.copy_from(cache, out)
        self.assertEqual(fired, [(old / first).stat().st_ino])
        self.assertNotEqual(fired[0], (cache / first).stat().st_ino)
        self.assert_no_output(out)

    def test_earlier_child_change_after_read_invalidates_held_inventory(self):
        cache = self.cache()
        out = self.root / "output"
        first, second = list(self.contents)[:2]
        read = F.checked_bytes
        fired = False

        def read_and_change(directory, name, expected, limit):
            nonlocal fired
            raw = read(directory, name, expected, limit)
            if directory.path == cache and name == second:
                fired = True
                # In-place edit does not change the directory's inventory or timestamps.
                (cache / first).write_bytes(b"changed")
            return raw

        with (patch.object(F, "checked_bytes", side_effect=read_and_change),
              self.assertRaisesRegex(ValueError, "changed after read")):
            F.copy_from(cache, out)
        self.assertTrue(fired)
        self.assert_no_output(out)

    def test_raced_empty_output_is_never_replaced_at_atomic_publication(self):
        cache = self.cache()
        out = self.root / "output"
        publish = F.rename_no_replace
        raced = []

        def racing_publish(source, name, destination, target):
            out.mkdir()
            raced.append(out.stat().st_ino)
            return publish(source, name, destination, target)

        with (patch.object(F, "rename_no_replace", side_effect=racing_publish),
              self.assertRaises(FileExistsError)):
            F.copy_from(cache, out)
        self.assertEqual(len(raced), 1)
        self.assertEqual(out.stat().st_ino, raced[0])
        self.assertEqual(list(out.iterdir()), [])
        self.assertEqual(list(self.root.glob(".scala-compilers-*")), [])

    def test_existing_or_linked_output_and_cache_roots_are_not_reused(self):
        cache = self.cache()
        out = self.root / "existing"
        out.mkdir()
        (out / "marker").write_bytes(b"preserve")
        with patch.object(F.subprocess, "run") as forbidden:
            with self.assertRaises(ValueError):
                F.copy_from(cache, out)
            with self.assertRaises(ValueError):
                F.fetch(out)
        forbidden.assert_not_called()
        self.assertEqual((out / "marker").read_bytes(), b"preserve")
        dangling = self.root / "dangling"
        dangling.symlink_to(self.root / "absent")
        with self.assertRaises(ValueError):
            F.copy_from(cache, dangling)
        self.assertTrue(dangling.is_symlink())
        alias = self.root / "linked-cache"
        alias.symlink_to(cache, target_is_directory=True)
        with self.assertRaises(ValueError):
            F.copy_from(alias, self.root / "new")
        self.assert_no_output(self.root / "new")


if __name__ == "__main__":
    unittest.main()
