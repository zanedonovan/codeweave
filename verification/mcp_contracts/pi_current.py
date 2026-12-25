"""Current Pi plugin registration in an isolated profile, using trusted local runtimes."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import tempfile
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT / "packaging"))
sys.path.insert(0, str(ROOT / "verification" / "quality"))
sys.path.insert(0, str(ROOT / "verification" / "clients"))
from client_assets import asset_file, asset_manifest
import local_only
from plugin_stdio import launch_config

PI_NAME = "@earendil-works/pi-coding-agent"
PI_VERSION = "1.11.0"
PI_ENTRY = "dist/bundle/cli.js"
DESCRIPTOR = {
    "command": "codeweave",
    "args": ["serve", "--mcp"],
    "description": "Explore the local indexed code graph. Check its revision and cite paths; inferred edges are not compiler proof.",
}
REMOVED = {"server": None, "skill": None}


def absolute(path: Path) -> Path:
    if not path.is_absolute():
        raise ValueError("supply an explicit absolute path")
    return path.resolve(strict=True)


def file_sha(path: Path) -> str:
    if not stat.S_ISREG(path.lstat().st_mode):
        raise ValueError("expected a regular file")
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def identity(path: Path, expected: str) -> str:
    if not re.fullmatch(r"[a-f0-9]{64}", expected):
        raise ValueError("expected lowercase SHA256")
    actual = file_sha(path)
    if actual != expected:
        raise ValueError(f"SHA256 mismatch: {path.name}")
    return actual


def unique_object(items):
    result = {}
    for key, value in items:
        if key in result:
            raise ValueError("duplicate Pi manifest field")
        result[key] = value
    return result


def validated_runtime(binary, node, package, expected):
    binary, node, package = map(absolute, (binary, node, package))
    if not package.is_dir():
        raise ValueError("expected the trusted local Pi package directory")
    manifest = asset_file(package, "package.json")
    entry = package / PI_ENTRY
    # Require the fixed entry's intervening directories and leaf to be regular,
    # without following a package-supplied symlink to another executable.
    current = package
    for part in PI_ENTRY.split("/"):
        current = current / part
        mode = current.lstat().st_mode
        if not (stat.S_ISREG(mode) if current == entry else stat.S_ISDIR(mode)):
            raise ValueError("unsafe Pi CLI entry")
    paths = {"binary": binary, "node": node, "piCli": entry, "piManifest": manifest}
    if set(paths) != set(expected):
        raise ValueError("all four expected SHA256 values are required")
    for label, path in paths.items():
        identity(path, expected[label])
    if not os.access(binary, os.X_OK) or not os.access(node, os.X_OK):
        raise ValueError("binary and Node must be executable")
    data = json.loads(manifest.read_bytes(), object_pairs_hook=unique_object)
    if (not isinstance(data, dict) or data.get("name") != PI_NAME or data.get("version") != PI_VERSION
            or data.get("bin") != {"pi": PI_ENTRY}):
        raise ValueError("unexpected Pi package identity or CLI entry")
    return package, paths


def matching_assets(root: Path, supplied: Path) -> dict[str, bytes]:
    """Only listed current source bytes are ever staged for the local install."""
    supplied = absolute(supplied)
    if not supplied.is_dir():
        raise ValueError("expected an explicit asset root")
    result = {}
    for name in asset_manifest(root):
        source = asset_file(root, name).read_bytes()
        candidate = asset_file(supplied, name).read_bytes()
        if candidate != source:
            raise ValueError(f"asset differs from matching source: {name}")
        result[name] = source
    return result


def check_descriptor(value, *, removed=False):
    expected = REMOVED if removed else {"server": DESCRIPTOR, "skill": None}
    if value != expected:
        raise ValueError("unexpected Pi current resource registration state")


def check_launcher(alias: Path, binary: Path, search_path: str, expected: str) -> None:
    found = shutil.which("codeweave", path=search_path)
    if (found is None or Path(found) != alias or not alias.is_symlink()
            or alias.resolve(strict=True) != binary):
        raise ValueError("private Codeweave launcher does not resolve to the pinned binary")
    identity(alias.resolve(strict=True), expected)


def private_launcher(work: Path, binary: Path, node: Path, expected: str):
    directory = work / "bin"
    directory.mkdir()
    alias = directory / "codeweave"
    alias.symlink_to(binary)
    search_path = str(directory) + os.pathsep + str(node.parent) + os.pathsep + os.defpath
    check_launcher(alias, binary, search_path, expected)
    return alias, search_path


def run(binary, package, node, assets, expected):
    package, paths = validated_runtime(binary, node, package, expected)
    supplied = absolute(assets)
    files = matching_assets(ROOT, supplied)
    hashes = {name: hashlib.sha256(body).hexdigest() for name, body in files.items()}
    with tempfile.TemporaryDirectory(prefix="codeweave-pi-current-") as directory:
        work = Path(directory).resolve()
        home = work / "home"
        agent = home / "pi"
        agent.mkdir(parents=True)
        project = work / "empty-project"
        project.mkdir()
        stage = work / "matching-assets"
        stage.mkdir()
        for name, body in files.items():
            dest = stage / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            with dest.open("xb") as stream:
                stream.write(body)
        plugin = stage / "plugin"
        src = plugin / "pi"
        alias, search_path = private_launcher(work, paths["binary"], paths["node"], expected["binary"])
        env = {
            "PATH": search_path,
            "HOME": str(home), "PI_CODING_AGENT_DIR": str(agent),
            "XDG_DATA_HOME": str(home / "data"), "XDG_CONFIG_HOME": str(home / "cfg"),
            "XDG_CACHE_HOME": str(home / "cache"), "PI_OFFLINE": "1", "NO_COLOR": "1",
            "SPANNERCG_NO_UPDATE_CHECK": "1", "DO_NOT_TRACK": "1",
        }
        # The local Pi process can use local socketpairs. External socket creation,
        # connect and io_uring are denied and checked by an independent control.
        with patch.object(local_only, "BLOCKED", ("socket", "connect", "io_uring_setup")):
            offline = local_only.child_sandbox()

        def execute(*args):
            result = subprocess.run(args, cwd=project, env=env, capture_output=True,
                                    preexec_fn=offline, timeout=60, text=True)
            if result.returncode:
                raise ValueError(f"isolated client check failed ({result.returncode}): {result.stderr[-450:]}")
            return result.stdout.strip()

        def vendor(*args):
            return execute(paths["node"], paths["piCli"], *args)

        control = execute(sys.executable, "-c", local_only.SOCKET_CONTROL)
        if control != "13" or vendor("--version") != PI_VERSION:
            raise ValueError("no versioned network-denied control")
        node_version = execute(paths["node"], "--version")
        vendor("install", src)
        if str(src) not in vendor("list"):
            raise ValueError("current local Pi package not registered")
        descriptor = json.loads(execute(paths["node"], HERE / "pi_resources.mjs", package))
        check_descriptor(descriptor)
        vendor("remove", src)
        if str(src) in vendor("list") or not (src / "index.js").is_file():
            raise ValueError("removal did not unregister the local package while preserving its source")
        check_descriptor(json.loads(execute(paths["node"], HERE / "pi_resources.mjs", package)), removed=True)

        # Only the already verified manifest launch is exercised. The fresh Pi
        # loader established its identity; the separate smoke is not a Pi session.
        _, args = launch_config(plugin)
        if list(args) != descriptor["server"]["args"]:
            raise ValueError("discovered Pi descriptor differs from the staged plugin launch")
        check_launcher(alias, paths["binary"], env["PATH"], expected["binary"])
        smoke = execute(sys.executable, "-B", ROOT / "verification/clients/plugin_stdio.py",
                        paths["binary"], "--plugin", plugin, "--launch-alias", alias)
        check_launcher(alias, paths["binary"], env["PATH"], expected["binary"])
        if "stdio initialize/list/explore. No agent/model/login." not in smoke:
            raise ValueError("missing independent stdio smoke result")
        if matching_assets(ROOT, stage) != files or matching_assets(ROOT, supplied) != files:
            raise ValueError("source or staged assets changed")
        for label, path in paths.items():
            identity(path, expected[label])
        return {
            "version": PI_VERSION, "nodeVersion": node_version, "runtimeSHA256": expected,
            "assetSHA256": hashes, "descriptor": descriptor["server"],
            "networkControlErrno": int(control), "installedListedLoadedRemoved": True,
            "privateLauncherResolvedToPinnedBinary": True,
            "independentStdio": smoke, "vendorModelSession": False, "vendorLogin": False,
            "qualification": "Actual Pi fresh-loader registration and separate real stdio smoke. "
                             "Trusted local package dependency tree is supplied by the operator; "
                             "these hashes do not authenticate every transitive dependency. "
                             "No npm, network, login, real profile, live vendor model session, or AGY test.",
        }
