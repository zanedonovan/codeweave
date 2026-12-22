#!/usr/bin/env python3
"""Check real Go and Python SCIP producers against the SQLite CLI. No fetch or upload."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

FIXTURES = Path(__file__).resolve().parent / "fixtures"


def require(condition, detail):
    if not condition:
        raise RuntimeError(f"acceptance failed: {detail}")


def run(*command, cwd=None, env=None):
    process = subprocess.run(command, cwd=cwd, env=env, text=True, capture_output=True,
                             stdin=subprocess.DEVNULL, timeout=120)
    if process.returncode:
        raise RuntimeError(f"{Path(command[0]).name} failed ({process.returncode}): "
                           f"{process.stderr[-2000:]} {process.stdout[-800:]}")
    return process.stdout.strip()


def check(args, w):
    binary = args.binary.resolve(strict=True)
    db = w / "graph.sqlite"
    def query(repo, *params):
        return json.loads(run(binary, "--db", db, "--repo", repo, *params))

    def publish(repo, root, artifact, retain=False):
        result = query(repo, "index", root, "--scip", artifact, *(["--store-source"] if retain else []))
        require(result["published"] and result["scip"]["coveredFiles"] > 0, (repo, result))
        return result["scip"]

    def edge(repo, caller, target_repo, target_name, kind):
        graph = query(repo, "callees", caller)
        source = graph["root"]["id"]
        targets = {n["id"] for n in graph["nodes"] if n["repo"] == target_repo and n["name"] == target_name}
        kinds = [e["kind"] for e in graph["edges"] if e["from"] == {"id": source, "repo": repo}
                 and e["to"]["repo"] == target_repo and e["to"]["id"] in targets and e["provenance"] == "scip"]
        require(kinds == [kind], (caller, target_name, kinds, graph))
        return graph

    result = {"fixture_origin": "original synthetic source; real compiler-produced indexes"}
    if args.go_emitter:
        go = args.go_emitter.resolve(strict=True)
        version = run(go, "--version")
        require(version == "0.2.10", ("expected scip-go 0.2.10", version))
        env = os.environ.copy()
        env.update(GOPROXY="off", GOSUMDB="off", GOTOOLCHAIN="local", GOTELEMETRY="off",
                   GOENV="off", GOFLAGS="", GOWORK="off", GOCACHE=str(w/"gocache"),
                   GOMODCACHE=str(w/"gomod"), HOME=str(w/"home"), GO111MODULE="on", CGO_ENABLED="0")
        (w/"home").mkdir()
        gov = run("go", "version", env=env, cwd=w)
        roots = {}
        for repo, module in [("supplier", "lib"), ("consumer", "app")]:
            root = w/repo
            shutil.copytree(FIXTURES/"go"/repo, root)
            roots[repo] = root
            def emit(version, name):
                out = w/(name+".scip")
                run(go, "index", "--module-version="+version, "--repository-remote=example.invalid/cart/"+module,
                    "--skip-tests", "-q", "-o", out, "./...", cwd=root, env=env)
                require(out.stat().st_size > 0, "producer wrote an empty index")
                return out
            if repo == "supplier":
                other_artifact = emit("v1.2.4", "other-version")
            artifact = emit("v1.2.3", repo)
        # Import consumer first: a missing supplier must not appear through guessed identities.
        stats = {"consumer": publish("consumer", roots["consumer"], w/"consumer.scip", retain=True)}
        stats["other-version"] = publish("other-version", roots["supplier"], other_artifact)
        early = query("consumer", "callees", "Checkout")
        require(not early["edges"], ("incorrect join across versions", early))
        stats["supplier"] = publish("supplier", roots["supplier"], w/"supplier.scip")
        # No fallback to source or package manager is possible for normal graph queries.
        for r, path in roots.items():
            path.rename(w/("archived-"+r))
        app = edge("consumer", "Checkout", "supplier", "SettleInvoice", "calls")
        edge("consumer", "GetCalculator", "supplier", "SettleInvoice", "references")
        require(set(app["revisions"]) == {"supplier", "consumer"}, app["revisions"])
        incoming = query("supplier", "callers", "SettleInvoice")
        actual = {(e["from"]["repo"], e["kind"], e["provenance"]) for e in incoming["edges"]}
        require(actual == {("consumer","calls","scip"),("consumer","references","scip")}, actual)
        src = query("supplier", "node", "SettleInvoice", "--include-code")["nodes"][0]["code"]
        retained = query("consumer", "node", "Checkout", "--include-code")["nodes"][0]["code"]
        require(not src["available"] and retained["available"] and "lib.SettleInvoice" in retained["text"],
                ("opt-in source boundary", src, retained))
        kinds = {}
        for caller, target in [("TypedCall","Identity"),("CommentCall","Scalar"),
                               ("WrappedCall","Scalar"),("Capture","Scalar")]:
            g = query("consumer", "callees", caller)
            ids = {n["id"] for n in g["nodes"] if n["repo"] == "consumer" and n["name"] == target}
            es = [e["kind"] for e in g["edges"] if e["provenance"] == "scip"
                  and e["to"]["id"] in ids and e["from"]["id"] == g["root"]["id"]]
            expected = "references" if caller == "Capture" else "calls"
            require(es == [expected], (caller, es, g))
            kinds[caller] = es[0]
        publish("fork", w/"archived-supplier", w/"supplier.scip")
        ambiguous = query("consumer", "callees", "Checkout")
        require(not ambiguous["edges"], ("ambiguous same-package definitions guessed", ambiguous))
        result["go"] = {"producer": "scip-go "+version, "sdk": gov, "scip": stats,
          "consumer_before_supplier": True, "different_module_version_not_linked": True,
          "consumer_call_to_supplier": True, "function_value_reference_not_call": True,
          "reverse_call_and_reference": True, "both_snapshots_identified": True,
          "absent_source_by_default_available_only_when_opted_in": True, "checked_after_checkout_removal": True,
          "duplicate_package_version_suppresses_link": True, "syntax_observations": kinds}
    if args.python_emitter:
        py = args.python_emitter.resolve(strict=True)
        version = run(py, "--version")
        require(version == "0.6.8", ("expected scip-python 0.6.8", version))
        root = w/"python"
        shutil.copytree(FIXTURES/"python",root)
        out = w/"python.scip"
        # Empty package environment: late-bound third party dependency evidence is not fabricated.
        config = w/"environment.json"
        config.write_text("[]\n", encoding="utf-8")
        run(py, "index", "--project-name=qa-cart", "--project-version=1.2.3",
            "--cwd", root, "--environment", config, "--output", out, "--quiet", cwd=w)
        stats = publish("python", root, out)
        root.rename(w/"archived-python")
        a = edge("python","checkout","python","settle_invoice","calls")
        b = edge("python","get_calculator","python","settle_invoice","references")
        require(all(g["root"]["filePath"]=="cart.py" and
                    any(n["filePath"]=="ledger.py" and n["name"]=="settle_invoice" for n in g["nodes"])
                    for g in (a,b)), "cross-file paths missing")
        result["python"] = {"producer": "@sourcegraph/scip-python@"+version, "scip": stats,
          "cross_file_call_and_reference": True, "checked_after_checkout_removal": True}
    return result


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("binary", type=Path)
    p.add_argument("--go-emitter", type=Path, help="scip-go 0.2.10; Go SDK also required on PATH")
    p.add_argument("--python-emitter", type=Path, help="@sourcegraph/scip-python 0.6.8")
    a = p.parse_args()
    if not (a.go_emitter or a.python_emitter):
        p.error("specify one or both producers")
    with tempfile.TemporaryDirectory(prefix="scip-interop-") as directory:
        print(json.dumps(check(a,Path(directory)), indent=2))
