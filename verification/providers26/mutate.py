"""Compile each deliberately disabled provider guard; use pinned dependencies read-only.

Run only after native suites passed against the integrated, frozen epoch.
An individual unchanged test must first pass, the compiling mutant must fail
that same test by assertion, and no unrelated test/compiler failure is credit.
"""
import argparse
import hashlib
import importlib.util
import io
import json
import os
import re
import subprocess
import tarfile
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
COMMON = HERE.parent / "constructed25" / "mutate.py"
SPEC = importlib.util.spec_from_file_location("lean_native_mutation_artifacts", COMMON)
ART = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(ART)
PLAN = [
    (
        "kmp-ignore-shadowed-primitive",
        "kotlin_package_collision",
        "kmp_common_import_and_declared_actual_withhold_cross_module_and_duplicate",
        "jvm_imports/kmp.rs",
        ".contains(&(k.0 .0.clone(), pkg.into()))",
        ".contains(&(k.0 .0.clone(), pkg.into())) && false",
    ),
    (
        "java-allow-instance-read-as-static",
        "java_wiring",
        "actual_static_field_reference_is_not_a_call_or_capitalization_guess",
        "java_wiring/static_reads.rs",
        'if !mod_has(d, "static") || mod_has(d, "private")',
        'if false && !mod_has(d, "static") || mod_has(d, "private")',
    ),
    (
        "go-ignore-method-set-compatibility",
        "declared_receivers",
        "go_interface_assignment_records_declaration_dependency_not_call",
        "go_interface_bindings.rs",
        "if !i.iter().all(",
        "if false && !i.iter().all(",
    ),
]


def check(repo, revision, target):
    sha = subprocess.check_output(
        ["git", "-C", repo, "rev-parse", revision + "^{commit}"], text=True
    ).strip()
    archive = subprocess.check_output(
        ["git", "-C", repo, "archive", sha, "crates/indexer"]
    )
    rows = []
    with tempfile.TemporaryDirectory(prefix="providers26-mutants-") as temp:
        w = Path(temp)
        out = w / "out"
        out.mkdir()
        with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
            tar.extractall(w, filter="data")
        root = w / "crates/indexer"
        rlib = out / "libcg_indexer.rlib"
        test = out / "subject"
        common = [
            "rustc", "--edition=2021", "-C", "debuginfo=0", "-C", "strip=symbols",
            "--cap-lints", "allow",
        ]
        env = {**os.environ, "TMPDIR": str(out), "CARGO_MANIFEST_DIR": str(root)}
        for name, suite, testcase, source, before, after in PLAN:
            deps, idx, testdeps, base = ART.metadata(target, suite)
            path = root / "src" / source
            original = path.read_text()
            assert original.count(before) == 1, (name, "exact source anchor")
            for mutant in (False, True):
                if mutant:
                    path.write_text(original.replace(before, after))
                for flags in [
                    ["--crate-type=rlib", "--crate-name", "cg_indexer",
                     "src/lib.rs", "-o", rlib, *idx],
                    ["--test", "tests/" + suite + ".rs", "-o", test, *testdeps(rlib)],
                ]:
                    subprocess.run([*common, *deps, *flags], cwd=root, env=env, check=True)
                result = subprocess.run(
                    [test, testcase, "--exact", "--test-threads=1"],
                    cwd=root, env=env, text=True, capture_output=True, timeout=60,
                )
                allocated = sum(
                    p.stat().st_blocks * 512 for p in w.rglob("*") if p.is_file()
                )
                assert allocated <= 250 * 1024**2, (name, allocated)
                failed = re.findall(r"^test (\S+) \.\.\. FAILED$", result.stdout, re.M)
                if mutant:
                    assert result.returncode != 0 and failed == [testcase], (
                        name, result.stdout[-2400:], result.stderr[-1200:]
                    )
                    assert "assertion failed" in result.stdout or "assertion `left == right` failed" in result.stdout, (
                        name, result.stdout[-2400:]
                    )
                else:
                    assert result.returncode == 0 and "1 passed; 0 failed" in result.stdout, (
                        name, result.stdout[-2400:]
                    )
                rows.append(dict(
                    name=name, mutation=mutant, suite=suite, test=testcase,
                    result="killed_expected_assertion" if mutant else "passed",
                    compiled=True, failed=failed, binary_sha256=ART.digest(test),
                    dependency_indexer_rlib_sha256=base, measured_private_bytes=allocated,
                    assertion=result.stdout[-2400:] if mutant else None,
                ))
                print(name, rows[-1]["result"], flush=True)
                rlib.unlink()
                test.unlink()
                if mutant:
                    path.write_text(original)
    return dict(
        subject=sha, verification_sha256=ART.digest(Path(__file__)),
        dependency_locator_sha256=ART.digest(COMMON),
        scope="Three selected source-provider guards only; shared dependencies read-only. "
              "Measured post-link isolated allocation, not peak linker usage.",
        rows=rows,
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("repository", type=Path)
    p.add_argument("revision")
    p.add_argument("target", type=Path)
    p.add_argument("output", type=Path)
    a = p.parse_args()
    res = check(a.repository.resolve(), a.revision, a.target.resolve())
    a.output.write_text(json.dumps(res, indent=2) + "\n")
