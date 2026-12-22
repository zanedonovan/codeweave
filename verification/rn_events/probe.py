#!/usr/bin/env python3
"""Real-CLI observations: three literal original cases, plus independent source controls."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
spec = importlib.util.spec_from_file_location("mobile", HERE.parent / "native_mobile/observe.py")
mobile = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mobile)
TYPED = {"possible_event_callback", "possible_event_subscription"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--upstream", type=Path, required=True)
    parser.add_argument("--before", type=Path, required=True)
    parser.add_argument("--after", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    a = parser.parse_args()
    up = a.upstream.resolve()
    assert subprocess.check_output(["git", "-C", up, "rev-parse", "HEAD"], text=True).strip() == mobile.PIN
    literal = json.loads(subprocess.check_output(
        ["node", HERE.parent / "quality/original_fixtures.cjs", up, "--native-and-app"]))
    folder = ROOT / "crates/indexer/tests/fixtures"
    cases = {}
    for key in ["event-java", "event-objc", "event-wrapper"]:
        files = json.loads((folder / "native_mobile" / (key + ".json")).read_text())
        actual, = [c for c in literal if c["files"] == files]
        cases[key] = (files, actual["test"])
    corrected = {p.name: p.read_text() for p in (folder / "rn_events").iterdir() if p.is_file()}
    cases["authored-positive"] = (corrected, None)
    neg = dict(corrected)
    neg["BatteryPackage.java"] = neg["BatteryPackage.java"].replace("new BatteryModule(ctx)", "new OtherModule(ctx)")
    neg["Place.m"] = neg["Place.m"].replace("RCT_EXPORT_MODULE(Place)", "RCT_EXPORT_MODULE(Other)")
    cases["authored-negative-no-registration"] = (neg, None)
    with tempfile.TemporaryDirectory() as work:
        w = Path(work)
        binaries = {}
        for role, exe in (("before", a.before), ("after", a.after)):
            binaries[role] = w / role
            shutil.copy2(exe, binaries[role])
        os.environ["LLVM_PROFILE_FILE"] = str(w / "%p-%m.profraw")
        observed = {}
        for key, (files, title) in cases.items():
            runs = mobile.run(files, binaries, up / "dist/bin/codegraph.js")
            typed = [e for e in runs["after"] if e[1] in TYPED]
            expected = ({("report", "possible_event_callback", "onBattery"),
                         ("reportLocation", "possible_event_subscription", "subscribePlace")}
                        if key == "authored-positive" else set())
            assert {(e[0][2],e[1],e[2][2]) for e in typed} == expected
            if title:
                assert any(e[1]=="calls" for e in runs["upstream"])
                assert not any(e[1]=="calls" for e in runs["after"])
            observed[key]={"originalTest":title, "filesSha256":{k:hashlib.sha256(v.encode()).hexdigest() for k,v in files.items()},
                           "crossFileEdges":runs}
        output={"scope":"Pinned literal false links are distinct from authored related positive/negative controls. Natural cross-file endpoints include original ranges. No source was compiled or run; no React Native host or delivery was exercised.",
                "originalRevision":mobile.PIN,"binarySha256":{k:hashlib.sha256(p.read_bytes()).hexdigest() for k,p in binaries.items()},
                "cases":observed}
    a.out.write_text(json.dumps(output,indent=2)+"\n")
    for k,row in observed.items():
        print(k,{role:len(es) for role,es in row["crossFileEdges"].items()})

if __name__=="__main__":
    main()
