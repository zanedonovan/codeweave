"""Optional Linux-only hosted descriptor QA; no release or operational-94 credit."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "packaging"), str(ROOT / "verification/quality")]
import linux_qa_attempt as A
import coverage as C

REPO = A.REPO
PREFIX = "refs/heads/qa/client-descriptor-"
PRODUCER_PREFIX = "qa/reference-linux-"
WORKFLOW = ".github/workflows/release-candidates.yml"
LIMIT = 2 * 1024 * 1024
ARTIFACT_LIMIT = 64 * 1024 * 1024
MAX_SAFE_INTEGER = (1 << 53) - 1
KEYS = ("run_id", "attempt", "artifact_id", "member_sha")
SCOPE = "linux-installed-descriptor-qa-only"


def need(v, message):
    if not v:
        raise ValueError(message)


def identity(values):
    need(set(values) == set(KEYS), "incomplete producer selection")
    need(all(isinstance(values[k], str) and re.fullmatch(r"[1-9][0-9]{0,19}", values[k])
             and int(values[k]) <= MAX_SAFE_INTEGER for k in KEYS[:-1]) and isinstance(values["member_sha"], str)
         and re.fullmatch(r"[a-f0-9]{64}", values["member_sha"]), "invalid producer identity")
    return dict(values)


def select(event, ref, inputs):
    if event == "push":
        match = re.fullmatch(re.escape(PREFIX) + r"([1-9][0-9]{0,19})-([1-9][0-9]{0,19})-([1-9][0-9]{0,19})-([a-f0-9]{64})", ref)
        need(match is not None, "invalid explicit descriptor QA branch")
        return identity(dict(zip(KEYS, match.groups())))
    need(event == "workflow_dispatch" and (ref == "refs/heads/main" or
         re.fullmatch(re.escape(PREFIX) + r"[A-Za-z0-9-]+", ref)), "wrong descriptor QA route")
    return identity(inputs)


def validate_producer(chosen, commit, run, jobs, artifact):
    chosen = identity(chosen)
    need(re.fullmatch(r"[a-f0-9]{40}", commit) is not None, "wrong source commit")
    string_id = lambda x: str(x) if type(x) is int and 0 < x <= MAX_SAFE_INTEGER else None
    need(string_id(run["id"]) == chosen["run_id"] and
         string_id(run["run_attempt"]) == chosen["attempt"] and
         run["path"] == WORKFLOW and run["event"] == "push" and
         run["head_sha"] == commit and run["status"] == "completed" and
         run["repository"]["full_name"] == REPO == run["head_repository"]["full_name"] and
         re.fullmatch(re.escape(PRODUCER_PREFIX) + r"[A-Za-z0-9._-]+", run["head_branch"]),
         "wrong exact Linux QA producer attempt")
    rows = jobs["jobs"]
    need(type(jobs["total_count"]) is int and jobs["total_count"] == len(rows) <= 100,
         "incomplete producer job inventory")
    for name in ("native (x86_64-unknown-linux-gnu)", "verify"):
        hits = [j for j in rows if j["name"] == name]
        need(len(hits) == 1 and hits[0]["status"] == "completed" and
             hits[0]["conclusion"] == "success" and hits[0]["head_sha"] == commit and
             string_id(hits[0]["run_id"]) == chosen["run_id"], "producer job not qualified")
    need(len([j for j in rows if j["name"].startswith("native (")]) == 1,
         "not a single Linux QA producer")
    origin = artifact["workflow_run"]
    need(string_id(artifact["id"]) == chosen["artifact_id"] and
         artifact["name"] == "verified-linux-qa-candidate-" + chosen["attempt"] and
         artifact["expired"] is False and type(artifact["size_in_bytes"]) is int and
         0 < artifact["size_in_bytes"] <= ARTIFACT_LIMIT and
         string_id(origin["id"]) == chosen["run_id"] and origin["head_sha"] == commit and
         origin["head_branch"] == run["head_branch"], "wrong verified QA artifact")
    return chosen


def read(path):
    return json.loads(A.small_bytes(path, LIMIT), object_pairs_hook=unique)


def unique(pairs):
    out = {}
    for key, value in pairs:
        need(key not in out, "duplicate evidence key")
        out[key] = value
    return out


def write(path, value):
    with path.open("x") as f:
        json.dump(value, f, sort_keys=True)
        f.write("\n")


def git(*args):
    return subprocess.check_output(["git", "-C", ROOT, *args], text=True, timeout=30).strip()


def source_fence(commit):
    need(git("rev-parse", "HEAD") == commit and not git("status", "--porcelain"),
         "candidate checkout differs or contains local edits")
    lines = ["verification/clients/descriptor_lifecycle.py", "verification/clients/descriptor_namespace.py",
             "verification/clients/hosted_descriptor_lifecycle.py", "verification/quality/coverage.py",
             "verification/quality/bounded_exec.py", "packaging/linux_qa_attempt.py", "packaging/release.py"]
    return git("rev-parse", "HEAD^{tree}"), {p: C.tracked_digest(ROOT, p) for p in lines}


def prepared(work, commit, chosen):
    return validate_producer(chosen, commit, read(work/"run.json"),
                             read(work/"jobs.json"), read(work/"artifact.json"))


def expected_checks():
    names = ("codex", "pi", "antigravity")
    return ["daemon ready on private fixture graph",
            *(n + " installed exact direct descriptor" for n in names),
            *(n + " same live session sees initial revision" for n in names),
            *(n + " existing session sees watcher publication" for n in names),
            *(n + " no future descriptor; existing session unaffected" for n in names),
            "uninstall preserves archive and ambient decoy", "exact private owner daemon drained",
            "private verified executable unchanged"]


def validate_result(data, host, member, runner_hash):
    need(data["host_namespace"] == host and data["network_namespace"] != host and
         data["local_control"] is True and data["capabilities_dropped"] is True and
         data["runner_rc"] == 0 and data["ready"] == data["after"], "unqualified namespace")
    for key in ("before", "ready", "after"):
        state = data[key]
        need(state["links"] == ["lo"] and all(r.get("dev") == "lo" and r.get("dst")
             not in (None, "default", "0.0.0.0/0", "::/0") for r in state["routes"]),
             "unqualified network state")
    result = data["result"]
    need(result["subject_sha256"] == member and result["harness_sha256"] == runner_hash and
         result["checks"] == expected_checks() and result["vendor_clients_invoked"] is False and
         result["model_or_login"] is False and result["operational_94_credit"] == 0 and
         result["raw_original_credit"] == 0, "incomplete or misbound descriptor lifecycle")
    return result


def rejected(work, phase, error):
    """Exclusive terminal for preflight failure; never invent a child receipt."""
    need(phase in ("selection", "producer-metadata"), "invalid early rejection phase")
    write(work/"terminal.json", {"scope": SCOPE, "status": "rejected", "release_gate_pass": False,
                                "phase": phase, "rejection_type": type(error).__name__,
                                "child_attempted": False, "child_observed": False})


def execute(work, assets, commit, chosen):
    result = {"scope": SCOPE, "status": "rejected", "release_gate_pass": False,
              "phase": "source-and-producer", "candidate_commit": commit,
              "producer_artifact_id": chosen["artifact_id"],
              "child_attempted": False, "child_observed": False}
    try:
        tree, drivers = source_fence(commit)
        prepared(work, commit, chosen)
        result.update(candidate_tree=tree, drivers=drivers, phase="archive-verification")
        expected = A.identity(commit, tree, chosen["run_id"], chosen["attempt"])
        tag = "v" + tomllib.loads((ROOT/"crates/cli/Cargo.toml").read_text())["package"]["version"]
        staged = work/"staged"
        A.prepare(tag, assets, staged, expected, ROOT)
        stamp = A.read_stamp(assets/A.STAMP)
        binary = staged/"codeweave"
        member = chosen["member_sha"]
        need(stamp["member_sha256"] == member == A.digest(binary), "independent member digest mismatch")
        result.update(producer=stamp, phase="isolated-child-preflight")
        home = work/"home"
        home.mkdir(mode=0o700)
        scratch = work/"scratch"
        scratch.mkdir(mode=0o700)
        env = {"HOME": str(home), "PATH": os.defpath, "LANG": "C.UTF-8", "LC_ALL": "C.UTF-8",
               "TMPDIR": str(scratch), "PYTHONDONTWRITEBYTECODE": "1", "DO_NOT_TRACK": "1"}
        host = os.readlink("/proc/self/ns/net")
        python = Path(sys.executable).resolve(strict=True)
        unshare = Path("/usr/bin/unshare").resolve(strict=True)
        # Use the existing kernel subreaper/pidfd supervisor and hard file cap.
        # The cap must accommodate a real executable copy in the child.
        C.enter_subreaper()
        out, err = work/"namespace.stdout", work/"namespace.stderr"
        argv = [python, "-I", "-S", ROOT/"verification/quality/bounded_exec.py",
                str(512*1024*1024), "-", "--", unshare, "--user", "--map-root-user",
                "--net", "--", python, "-I", "-S", ROOT/"verification/clients/descriptor_namespace.py",
                host, ROOT/"verification/clients/descriptor_lifecycle.py", binary, member]
        result.update(phase="isolated-child", child_attempted=True)
        record = C.bounded_control(argv, ROOT, env, out, err, 450)
        result.update(ownership=record, child_observed=True)
        for path in (out, err):
            # Record bounded actual streams. Oversized/failing runs do not qualify.
            size = path.stat().st_size
            result[path.name] = {"size": size, "sha256": A.digest(path) if size else hashlib.sha256(b"").hexdigest()}
            need(size <= LIMIT, "oversized actual namespace output")
        need(record["actual_rc"] == 0 and record["timed_out"] is False and
             record["ownership_verified"] is True and record["owned_drain"] is True and
             record["adopted"] == [], "owned isolated lifecycle rejected")
        observation = read(out)
        result["observation"] = validate_result(observation, host, member,
                                               drivers["verification/clients/descriptor_lifecycle.py"])
        result["network"] = {k: observation[k] for k in
                             ("host_namespace", "network_namespace", "before", "ready", "after",
                              "local_control", "capabilities_dropped")}
        need(source_fence(commit) == (tree, drivers) and A.digest(binary) == member and
             A.read_stamp(assets/A.STAMP) == stamp, "candidate custody changed")
        result.update(status="passed", phase="complete")
    except Exception as error:
        result["rejection_type"] = type(error).__name__
        raise
    finally:
        write(work/"terminal.json", result)
    print(json.dumps({"status": result["status"], "scope": SCOPE, "release_gate_pass": False}))


def early_terminal(work, outcomes):
    # Outside the owned runner, only step outcomes are available. Never invent
    # a process receipt if the lifecycle step itself was attempted.
    if (work/"terminal.json").exists():
        return
    work.mkdir(mode=0o700, exist_ok=True)
    need(set(outcomes) == {"select", "metadata", "download", "lifecycle"} and
         all(v in ("success", "failure", "cancelled", "skipped") for v in outcomes.values()),
         "invalid workflow step outcome")
    phase = next((name for name in ("select", "metadata", "download") if outcomes[name] != "success"),
                 "lifecycle-receipt-missing")
    result = {"scope": SCOPE, "status": "rejected", "release_gate_pass": False,
              "phase": phase, "workflow_outcomes": outcomes, "child_observed": False}
    if outcomes["lifecycle"] == "skipped":
        result["child_attempted"] = False
    write(work/"terminal.json", result)
    # A successful Actions step is not lifecycle custody. Keep the rejected
    # terminal, and prevent an all-green workflow if the actual receipt is absent.
    if outcomes["lifecycle"] == "success":
        raise ValueError("successful lifecycle step has no actual terminal")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("action", choices=("select", "validate", "execute", "early-terminal"))
    p.add_argument("--work", type=Path, required=True)
    p.add_argument("--assets", type=Path)
    a = p.parse_args()
    if a.action == "early-terminal":
        early_terminal(a.work, {k: os.environ[k.upper()+"_OUTCOME"]
                               for k in ("select", "metadata", "download", "lifecycle")})
        return
    if a.action == "select":
        a.work.mkdir(mode=0o700)
    try:
        need(os.environ.get("GITHUB_REPOSITORY") == REPO, "wrong repository")
        commit = os.environ["GITHUB_SHA"]
        chosen = select(os.environ["GITHUB_EVENT_NAME"], os.environ["GITHUB_REF"],
                        {k: os.environ.get("INPUT_"+k.upper(), "") for k in KEYS})
        if a.action == "select":
            write(a.work/"selection.json", chosen)
            with Path(os.environ["GITHUB_OUTPUT"]).open("a") as out:
                for k, v in chosen.items():
                    out.write(k+"="+v+"\n")
        else:
            need(read(a.work/"selection.json") == chosen, "selection changed")
            if a.action == "validate":
                prepared(a.work, commit, chosen)
            else:
                need(a.assets is not None, "verified asset directory required")
                execute(a.work, a.assets, commit, chosen)
    except Exception as error:
        # execute() records its actual stage/child evidence once it starts.
        # Errors before it enters, including missing assets, get a pre-child terminal.
        if not (a.work/"terminal.json").exists():
            rejected(a.work, "selection" if a.action == "select" else "producer-metadata", error)
        raise


if __name__ == "__main__":
    main()
