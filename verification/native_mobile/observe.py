#!/usr/bin/env python3
"""Compare typed cross-file edges from three real CLIs on pinned byte-identical inputs."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE.parent / "quality"))
from framework_matrix import PIN, read


def digest(b):
    return hashlib.sha256(b).hexdigest()


def enriched(key, original):
    files = dict(original)
    if key == "rn-legacy":
        files["RNThing.java"] = ("import com.facebook.react.bridge.ReactContextBaseJavaModule;\n"
                                 "import com.facebook.react.bridge.ReactMethod;\n" + files["RNThing.java"])
        files["RNThing.m"] = "#import <React/RCTBridgeModule.h>\n" + files["RNThing.m"]
    elif key == "expo-platforms":
        n = next(n for n in files if n.endswith(".kt"))
        files[n] = "import expo.modules.kotlin.modules.ModuleDefinition\n" + files[n]
        files["run.ts"] = ("import {requireNativeModule} from 'expo-modules-core';\n"
                           "const service=requireNativeModule('ExpoBattery');\n"
                           "export function read(){return service.getBatteryLevelAsync();}")
    elif key == "fabric":
        files["package.json"] = json.dumps({
            "dependencies": {"react-native": "*"},
            "codegenConfig": {"name": "AppSpec", "type": "components", "jsSrcsDir": "spec",
                              "ios": {"componentProvider": {"MyView": "MappedView"}}}
        }, separators=(",", ":"))
        n = "ios/MyView.mm"
        files[n] = ("#import <React/RCTViewComponentView.h>\n" + files[n]
                    .replace("UIView", "RCTViewComponentView").replace("MyViewView", "MappedView"))
    else:
        return None
    return files


def run(files, binaries, original):
    with tempfile.TemporaryDirectory() as w:
        ws = Path(w)
        src = ws / "src"
        home = ws / "home"
        home.mkdir()
        for relative, content in files.items():
            dest = src / relative
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(content)
        env = dict(os.environ, HOME=str(home), XDG_CONFIG_HOME=str(home),
                   SPANNERCG_NO_DAEMON="1", SPANNERCG_WORKERS="2", SPANNERCG_KERNEL="0")
        # No tool indexes a previous tool's generated database.
        result = {}
        for role, exe in [*binaries.items(), ("upstream", original)]:
            if role == "upstream":
                db = src / ".spannercg/spannercg.db"
                cmd = ["node", exe, "index", src, "--quiet"]
            else:
                db = ws / (role + ".sqlite")
                cmd = [exe, "--db", db, "--repo", "sample", "index", src]
            subprocess.run(cmd, check=True, capture_output=True, env=env, timeout=90)
            graph, _, _ = read(db, role != "upstream")
            result[role] = sorted(e for e in graph if e[0][0] != e[2][0])
        return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream", type=Path)
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    a = parser.parse_args()
    up = a.upstream.resolve()
    assert subprocess.check_output(["git", "-C", up, "rev-parse", "HEAD"], text=True).strip() == PIN
    tests = json.loads(subprocess.check_output(
        ["node", HERE.parent / "quality/original_fixtures.cjs", up, "--native-and-app"]))
    bins = {"baseline": a.baseline.resolve(), "candidate": a.binary.resolve()}
    results = {"upstream": PIN, "binary_sha256": {k: digest(v.read_bytes()) for k, v in bins.items()},
               "scope": "Cross-file raw edges, projected [file,kind,name,startLine,endLine], edge kind. "
                        "Full symbol ranges retained. These static source fixtures do not validate device/runtime wiring.",
               "cases": {}}
    expected = {"expo-ios": ["calls"], "expo-platforms": [], "rn-legacy": [], "fabric": ["calls", "imports"],
                "event-java": [], "event-objc": [], "event-wrapper": [],
                "expo-platforms+proof": ["calls"]*2+["platform_alternative"]*2,
                "rn-legacy+proof": ["calls"]*2+["platform_alternative"]*2,
                "fabric+proof": ["calls", "implements_native_view", "imports"]}
    for path in sorted((ROOT / "crates/indexer/tests/fixtures/native_mobile").glob("*.json")):
        key = path.stem
        original = json.loads(path.read_text())
        literal, = [x for x in tests if x["files"] == original]
        for tag, files in [(key, original), (key+"+proof", enriched(key, original))]:
            if files is None:
                continue
            observed = run(files, bins, up / "dist/bin/codegraph.js")
            assert sorted(e[1] for e in observed["candidate"]) == expected[tag], (tag, observed)
            if tag == "expo-ios":
                assert observed["upstream"] == observed["candidate"]
            result = {"upstream_test": [literal["suite"], literal["test"]],
                      "input": "literal" if tag == key else "controlled proof added (see enriched())",
                      "sha256": {p: digest(s.encode()) for p, s in sorted(files.items())}, "edges": observed}
            results["cases"][tag] = result
            print(tag, {tool: len(edges) for tool, edges in observed.items()}, flush=True)
    if results["binary_sha256"] != {k: digest(v.read_bytes()) for k, v in bins.items()}:
        raise RuntimeError("CLI changed during measurement; use immutable binary copies")
    a.out.write_text(json.dumps(results, ensure_ascii=False, separators=(",", ":"), sort_keys=True)+"\n")


if __name__ == "__main__":
    main()
