#!/usr/bin/env python3
"""Independent source-truth controls on three pinned public fixtures and three labelled repairs."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from framework_matrix import HERE, PIN, read


def ident(e):
    left, kind, right = e
    return (left[0], left[2], kind, right[0], right[2], right[3])


def cases(up):
    tests = json.loads(subprocess.check_output(["node", HERE / "original_fixtures.cjs", up, "--all-static"]))
    by = {prefix: next(r for r in tests if r["suite"].startswith(prefix))["files"]
          for prefix in ("mediatr-dispatch", "vuex-dispatch", "celery-dispatch")}
    for label, files in by.items():
        fixed = dict(files)
        member = lambda fn, number: ("ThingsController.cs", fn, "calls", "Handlers.cs", "Handle", number)
        if label == "mediatr-dispatch":
            positive = [member("GetThings", 6), member("Create", 9), member("Delete", 12)]
            conditional = member("Notify", 15)
            assert files["ThingsController.cs"].count("ISender") == 2
            fixed["ThingsController.cs"] = files["ThingsController.cs"].replace("ISender", "IMediator")
            reason = "ISender in the fixture implements Send but not Publish; no local extension supplies Publish. Replacing both declared types with IMediator supplies both capabilities."
            status = "contradicted"
        elif label == "vuex-dispatch":
            positive = [("store/modules/user.js", "login", "calls", "store/modules/user.js", "SET_TOKEN", 6)]
            conditional = ("app.js", "bootstrap", "calls", "store/modules/user.js", "login", 9)
            assert "store/index.js" not in files and "store.js" not in files
            fixed["store/index.js"] = ("import {createStore} from 'vuex';\nimport unit from './modules/user';\n"
                                       "export default createStore({modules:{user:unit}});\n")
            reason = "The original imports ./store, absent from its entire fixture. Registration as user is unknown; supplying that module establishes it."
            status = "unestablished"
        else:
            c = lambda path, fn, number: ("views.py", "handle_request", "calls", path, fn, number)
            positive = [c("tasks.py", "send_email", 6), c("services/tickets.py", "invalidate_cache", 5)]
            conditional = c("tasks.py", "crunch", 11)
            assert "myapp/celery.py" not in files
            fixed["myapp/celery.py"] = "from celery import Celery\napp = Celery('local')\n"
            reason = "crunch is decorated with app.task, but the original fixture does not contain myapp.celery.app. A new source file constructing a real Celery() supplies that static evidence."
            status = "unestablished"
        yield label, files, positive, conditional, reason, status
        yield label + "/repaired", fixed, positive + [conditional], None, reason, "repaired"


def measure(up, binary, name, files, positives, forbidden, reason, status):
    with tempfile.TemporaryDirectory() as work:
        w = Path(work)
        d, h = w / "project", w / "home"
        d.mkdir(); h.mkdir()
        for path, content in files.items():
            dest = d / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(content)
        repo = "case"; db = w / "rust.db"
        env = dict(os.environ, HOME=str(h), XDG_CONFIG_HOME=str(h), SPANNERCG_KERNEL="0",
                   SPANNERCG_NO_DAEMON="1", SPANNERCG_WORKERS="1")
        for cmd in ([binary, "--db", db, "--repo", repo, "index", d],
                    ["node", up / "dist/bin/codegraph.js", "index", d, "--quiet"]):
            subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, env=env, timeout=60)
        ug = read(d / ".spannercg/spannercg.db", False)
        rg = read(db, True)
        label = name.split("/")[0]
        originals = ug[1].get(label, set())
        scope = set(positives) | ({forbidden} if forbidden else set())
        by_key = {ident(e): e for e in originals}
        if set(by_key) != scope or len(by_key) != len(originals):
            raise ValueError(f"{name}: control drift/missing reference endpoints: {sorted(set(by_key)^scope)}")
        rows = []
        for key in sorted(scope):
            e = by_key[key]
            rows.append({"pair": e, "truth": status if key == forbidden else "supported",
                         "reference_emits": True, "port_emits": e in rg[0]})
        return {"case": name, "input_sha256": {k: hashlib.sha256(v.encode()).hexdigest() for k,v in sorted(files.items())},
                "reason": reason, "controls": rows,
                "reference_tagged_pairs_outside_controls": 0,
                "port_tagged_pairs_outside_controls": sorted(set(rg[1].get(label, set()))-set(by_key.values()))}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream", type=Path); parser.add_argument("binary", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    opt = parser.parse_args()
    up, b = opt.upstream.resolve(), opt.binary.resolve()
    if subprocess.check_output(["git","-C",up,"rev-parse","HEAD"],text=True).strip() != PIN:
        raise SystemExit("unexpected original revision")
    rows = [measure(up, b, *args) for args in cases(up)]
    with b.open("rb") as stream: sha = hashlib.file_digest(stream, "sha256").hexdigest()
    result = {"reference": PIN, "binary_sha256": sha,
              "scope": "Six static reference fixtures, including explicitly marked counterfactuals; exact graph endpoint file/kind/name/declaration row range and edge kind, not executed framework applications. A reference pair is not assumed correct. Unestablished origins should abstain. Controlled API contract: https://github.com/LuckyPennySoftware/MediatR/tree/v12.4.1/src/MediatR .",
              "cases": rows}
    opt.out.write_text(json.dumps(result, indent=2) + "\n")
    failed = False
    for r in rows:
        wanted = [s for s in r["controls"] if s["truth"] == "supported"]
        excluded = [s for s in r["controls"] if s["truth"] != "supported"]
        misses = sum(not s["port_emits"] for s in wanted)
        unsafe = sum(s["port_emits"] for s in excluded)
        extras = len(r["port_tagged_pairs_outside_controls"])
        print(f"{r['case']}: supported {len(wanted)-misses}/{len(wanted)}, unwanted {unsafe}/{len(excluded)}, unreviewed extra {extras}")
        failed |= bool(misses or unsafe or extras)
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
