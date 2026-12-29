#!/usr/bin/env python3
"""Real original/main201/candidate CLI comparison on identical authored inputs."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

UPSTREAM = "0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
BASELINE = "ce8146ff6ccd4af71eddc88dc2fbaf035553c211"
PATHS = [
    "e2e/root.spec.ts",
    "packages/web/e2e/cart.spec.ts",
    "packages/web/unit/cart.spec.ts",
    "packages/web/e2e/nested/deep.spec.ts",
    "packages/web/not_e2e/faux.spec.ts",
    "packages/web/e2e/cart.spec.ts.extra.ts",
    "packages/web/e2e/x.spec.ts",
    "packages/web/e2e/xA.spec.ts",
    "packages/web/e2e/a+b.spec.ts",
    "packages/web/e2e/cart.ts",
]
ORPHAN = "packages/web/e2e/orphan.spec.ts"
PATTERNS = [
    None, "", "e2e/*.spec.ts", "cart.spec.ts", "e2e/root.spec.ts",
    "packages/web/unit/cart.spec.ts", "**/e2e/*.spec.ts", "e2e/x?.spec.ts",
    "e2e/a+b.spec.ts", "missingDir/*.spec.ts", "e2e/", "*.spec.ts",
]


def sha(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def fixture(root):
    contents = {
        "src/pay.ts": "export function pay() { return 7; }\n",
        ORPHAN: "export function orphan() { return 0; }\n",
    }
    for i, path in enumerate(PATHS):
        rel = os.path.relpath("src/pay", Path(path).parent)
        contents[path] = (
            f"import {{ pay }} from '{rel}';\n"
            f"export function caller{i}() {{ return pay(); }}\n"
        )
    for name, body in contents.items():
        dest = root / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(body, encoding="utf-8")
    return {name: sha(root / name) for name in sorted(contents)}


def main():
    if len(sys.argv) != 4:
        raise SystemExit("usage: replay_current.py UPSTREAM_CHECKOUT BASELINE_BIN|--historical-baseline CANDIDATE_BIN")
    historical = sys.argv[2] == "--historical-baseline"
    upstream = Path(sys.argv[1]).resolve(strict=True)
    before = None if historical else Path(sys.argv[2]).resolve(strict=True)
    after = Path(sys.argv[3]).resolve(strict=True)
    # Counts transcribed from the actual earlier main201 and pinned upstream
    # run. Its raw payload and binary were lost with the temporary executor.
    historical_counts = {
        None: (10, 10), "": (10, 0), "e2e/*.spec.ts": (7, 1),
        "cart.spec.ts": (3, 0), "e2e/root.spec.ts": (1, 1),
        "packages/web/unit/cart.spec.ts": (1, 1),
        "**/e2e/*.spec.ts": (5, 6), "e2e/x?.spec.ts": (1, 0),
        "e2e/a+b.spec.ts": (1, 0), "missingDir/*.spec.ts": (0, 0),
        "e2e/": (9, 0), "*.spec.ts": (9, 8),
    }
    binary = upstream / "dist/bin/codegraph.js"
    version = subprocess.check_output(
        ["git", "-C", upstream, "rev-parse", "HEAD"], text=True
    ).strip()
    assert version == UPSTREAM, (version, UPSTREAM)
    if before is not None:
        assert sha(before) != sha(after), "supply distinct frozen baseline and candidate"
    receipt = {
        "upstream_commit": version,
        "upstream_source_sha256": sha(upstream / "src/bin/codegraph.ts"),
        "upstream_dist_sha256": sha(binary),
        "baseline_declared_commit": BASELINE,
        "baseline_sha256": sha(before) if before is not None else None,
        "baseline_mode": "historical observed counts only; no surviving raw before artifact" if historical else "fresh actual before artifact",
        "historical_lost_baseline_sha256": "be313e6935fbb373612130ba191c9938e487aa4d4c53fbc413e1a864dbd9280f" if historical else None,
        "candidate_sha256": sha(after),
        "patterns": [],
        "controls": {},
    }
    with tempfile.TemporaryDirectory(prefix="affected-replay-") as tmp:
        root = Path(tmp).resolve()
        home = root / "home"
        home.mkdir()
        lanes = ["original", "candidate"] if historical else ["original", "baseline", "candidate"]
        roots = {lane: root / lane for lane in lanes}
        fixtures = {lane: fixture(site) for lane, site in roots.items()}
        assert len(set(tuple(x.items()) for x in fixtures.values())) == 1
        receipt["fixture_sha256"] = fixtures["original"]
        env = dict(os.environ, HOME=str(home), XDG_CONFIG_HOME=str(home),
                   SPANNERCG_NO_DAEMON="1", SPANNERCG_KERNEL="0",
                   SPANNERCG_NO_WATCH="1", SPANNERCG_WORKERS="2")
        calls = 0

        def run(argv, *, stdin=None, ok=True, no_stdout_on_failure=False):
            nonlocal calls
            calls += 1
            r = subprocess.run(argv, env=env, input=stdin, capture_output=True,
                               text=True, timeout=30)
            assert bool(r.returncode == 0) == ok, (argv, r.returncode, r.stderr)
            if not ok and no_stdout_on_failure:
                assert not r.stdout, (argv, r.stdout)
            return r.stdout

        run(["node", binary, "index", "--quiet", roots["original"]])
        original = ["node", binary, "affected", "-p", roots["original"]]
        base = [before, "--db", root / "before.db", "--repo", "sample"] if before is not None else None
        cand = [after, "--db", root / "after.db", "--repo", "sample"]
        if base is not None:
            run(base + ["index", "--quiet", roots["baseline"]])
        run(cand + ["index", "--quiet", roots["candidate"]])
        modes = {
            "original": original,
            "candidate_local": cand + ["affected", "-p", roots["candidate"]],
            "candidate_native": cand + ["affected"],
        }
        if base is not None:
            modes["baseline_local"] = base + ["affected", "-p", roots["baseline"]]
            modes["baseline_native"] = base + ["affected"]
        for pattern in PATTERNS:
            args = ["src/pay.ts", "--json"]
            if pattern is not None:
                args.extend(["--filter", pattern])
            rows = {lane: json.loads(run(cmd + args)) for lane, cmd in modes.items()}
            for lane, v in rows.items():
                assert v["changedFiles"] == ["src/pay.ts"], (lane, pattern, v)
                assert v["totalDependentsTraversed"] == len(PATHS), (lane, pattern, v)
                assert ORPHAN not in v["affectedTests"], (lane, pattern, v)
                if lane != "original":
                    assert not v["truncated"] and not v["missingFiles"], v
            if historical:
                observed_original, observed_native = historical_counts[pattern]
                assert len(rows["original"]["affectedTests"]) == observed_original, (pattern, rows)
                assert len(rows["candidate_native"]["affectedTests"]) == observed_native, (pattern, rows)
            else:
                assert rows["baseline_native"] == rows["candidate_native"], (pattern, rows)
            assert rows["original"]["affectedTests"] == rows["candidate_local"]["affectedTests"], (pattern, rows)
            assert rows["candidate_local"]["revision"] == rows["candidate_native"]["revision"]
            receipt["patterns"].append({
                "filter": pattern,
                "totalDependentsTraversed": len(PATHS),
                **({"historical_original_count": historical_counts[pattern][0],
                    "historical_baseline_local_count": historical_counts[pattern][1],
                    "historical_baseline_native_count": historical_counts[pattern][1]} if historical else {}),
                **{lane: row["affectedTests"] for lane, row in rows.items()},
            })

        candidate = modes["candidate_local"]
        quiet_args = ["--stdin", "--filter", "cart.spec.ts", "--quiet"]
        orig_quiet = run(original + quiet_args, stdin="./src/pay.ts\n")
        cand_quiet = run(candidate + quiet_args, stdin="./src/pay.ts\n")
        assert orig_quiet == cand_quiet
        receipt["controls"]["stdin_quiet"] = cand_quiet.splitlines()
        orphan_args = [ORPHAN, "--filter", "e2e/*.spec.ts", "--quiet"]
        assert run(original + orphan_args) == run(candidate + orphan_args) == ORPHAN + "\n"
        receipt["controls"]["explicit_changed_orphan"] = ORPHAN

        for pattern in ["?", "a???", "*??", "**??"]:
            run(original + ["src/pay.ts", "--filter", pattern], ok=False)
            run(candidate + ["src/pay.ts", "--filter", pattern], ok=False,
                no_stdout_on_failure=True)
        for pattern in ["😀?", "e2e/\n*", "a" * 4097]:
            run(candidate + ["src/pay.ts", "--filter", pattern], ok=False,
                no_stdout_on_failure=True)
        receipt["controls"]["invalid_filter_refusals"] = 7
        foreign = root / "foreign"
        foreign.mkdir()
        for cmd in [
            cand + ["affected", "-p", foreign, "src/pay.ts", "--filter", "*"],
            candidate + ["../foreign/pay.ts", "--filter", "*"],
            candidate + [foreign / "pay.ts", "--filter", "*"],
        ]:
            run(cmd, ok=False, no_stdout_on_failure=True)
        receipt["controls"]["foreign_scope_refusals"] = 3

        args = ["src/pay.ts", "--json", "--filter", "e2e/*.spec.ts"]
        previous = json.loads(run(candidate + args))
        (roots["candidate"] / "src/pay.ts").unlink()
        (roots["candidate"] / "e2e/root.spec.ts").unlink()
        assert previous == json.loads(run(candidate + args))
        receipt["controls"]["deleted_identifiers_preserve_snapshot"] = True
        receipt["calls"] = calls
    if not historical:
        assert receipt["patterns"][2]["baseline_local"] != receipt["patterns"][2]["original"]
    print(json.dumps(receipt, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
