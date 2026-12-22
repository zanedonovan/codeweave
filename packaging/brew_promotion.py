#!/usr/bin/env python3
"""Authenticate an upstream published Codeweave release against the successful draft run. No remote writes."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tomllib

from release import TARGETS, digest, name, stable_formula, version_tag

REPO = "zanedonovan/codeweave"
CANDIDATE = ".github/workflows/release-candidates.yml"
MARKER = re.compile(r"^Codeweave-Candidate: ([1-9][0-9]*)/([1-9][0-9]*) ([0-9a-f]{40})$", re.M)
SHA = re.compile(r"[0-9a-f]{40}")
MAX_ARCHIVE = 512 * 1024 * 1024


def check(ok, reason):
    if not ok:
        raise ValueError(reason)


def identity(release, tag, release_id, sha):
    version_tag(tag)
    check(SHA.fullmatch(sha), "invalid candidate commit")
    check(type(release_id) is int and release_id > 0 and release.get("id") == release_id,
          "unexpected release identity")
    check(release.get("tag_name") == tag and release.get("draft") is False
          and release.get("prerelease") is False and release.get("published_at"),
          "not a published stable release of the requested tag")
    marks = MARKER.findall(release.get("body") or "")
    check(len(marks) == 1 and marks[0][2] == sha, "missing or ambiguous same-commit candidate attestation")
    expected = {name(tag,target) for target in TARGETS} | {"SHA256SUMS"}
    inventory = {}
    for item in release.get("assets", []):
        key = item.get("name")
        check(key in expected and key not in inventory, "unexpected or duplicate release asset")
        oid, size, by_hash = item.get("id"), item.get("size"), item.get("digest")
        check(type(oid) is int and oid > 0 and item.get("state") == "uploaded"
              and type(size) is int and 0 < size <= (16384 if key == "SHA256SUMS" else MAX_ARCHIVE)
              and isinstance(by_hash,str) and re.fullmatch(r"sha256:[0-9a-f]{64}",by_hash),
              "unverified or oversized GitHub release asset")
        inventory[key] = {"id":oid,"size":size,"sha256":by_hash[7:]}
    check(set(inventory) == expected and len({a["id"] for a in inventory.values()}) == len(expected),
          "incomplete or duplicated asset identity")
    return {"release_id":release_id,"tag":tag,"sha":sha,"run":int(marks[0][0]),
            "attempt":int(marks[0][1]),"assets":inventory}


def check_run(meta, run, jobs, workflow):
    path = run.get("path")
    allowed_paths = {CANDIDATE, CANDIDATE+"@"+meta["tag"], CANDIDATE+"@refs/tags/"+meta["tag"]}
    check(type(workflow.get("id")) is int and workflow.get("path") == CANDIDATE
          and run.get("workflow_id") == workflow["id"], "unknown candidate workflow identity")
    check(run.get("id") == meta["run"] and run.get("run_attempt") == meta["attempt"]
          and path in allowed_paths and run.get("event") == "workflow_dispatch"
          and run.get("head_sha") == meta["sha"] and run.get("head_branch") == meta["tag"]
          and run.get("conclusion") == "success" and run.get("status") == "completed"
          and run.get("repository",{}).get("full_name") == REPO
          and run.get("head_repository",{}).get("full_name") == REPO,
          "candidate does not come from the successful tagged workflow on this repository")
    required = {"coverage","source-truth","whole-bodies","full-local-parity","mutation","verify","draft"}
    rows = jobs.get("jobs", [])
    check(len(rows) == jobs.get("total_count") and 0 < len(rows) <= 100,
          "incomplete workflow job inventory")
    for gate in required:
        matches = [j for j in rows if j["name"] == gate]
        check(len(matches) == 1 and matches[0].get("conclusion") == "success",
              f"candidate gate {gate} did not succeed")
    for prefix in ("native (","brew-native ("):
        native = [j for j in rows if j["name"].startswith(prefix)]
        check(len(native) == len(TARGETS) and {j["name"] for j in native} == {prefix + t + ")" for t in TARGETS}
              and all(j.get("conclusion") == "success" for j in native), "incomplete native acceptance")


def compare_sums(trusted, public):
    check(trusted.is_file() and not trusted.is_symlink() and 0 < trusted.stat().st_size <= 16384
          and trusted.read_bytes() == public.read_bytes(), "public bytes differ from strict candidate evidence")


def transition(existing, generated, tag):
    """The first HEAD-only formula has no version. Later updates may move strictly forward."""
    if existing == generated:
        return
    versions = re.findall(r'^  version "([0-9]+\.[0-9]+\.[0-9]+)"$', existing, flags=re.M)
    if not versions:
        check("releases/download/" not in existing and re.search(r'^  head "https://github.com/zanedonovan/codeweave.git", branch: "main"$', existing, flags=re.M),
              "unrecognized existing tap formula")
        return
    version = lambda x: tuple(map(int,version_tag(x)[1:].split(".")))
    check(len(versions) == 1 and version("v"+versions[0]) < version(tag),
          "automatic formula promotion cannot overwrite the same or a newer version")


def output(*argv):
    return subprocess.check_output(argv, text=True).strip()


def gh_json(path):
    return json.loads(output("gh","api",f"repos/{REPO}/{path}"))


def current_event():
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
    check(event.get("action") == "published" and os.environ["GITHUB_REPOSITORY"] == REPO
          and event["repository"]["full_name"] == REPO and event["repository"].get("private") is False
          and event["repository"]["default_branch"] == "main",
          "expected stable published event from the Codeweave public tap on main")
    tag, sha, release_id = os.environ["GITHUB_REF_NAME"], os.environ["GITHUB_SHA"], event["release"]["id"]
    check(os.environ["GITHUB_REF"] == "refs/tags/"+tag, "event does not refer to a tag")
    at_event = identity(event["release"], tag, release_id, sha)
    latest = identity(gh_json(f"releases/{release_id}"), tag, release_id, sha)
    check(latest == at_event, "published release identity, candidate or asset digests changed")
    return latest


def prepare(out):
    meta = current_event()
    tag, sha, run, attempt = (meta[k] for k in ("tag","sha","run","attempt"))
    check(output("git","rev-parse","HEAD") == sha == output("git","rev-parse","--verify",f"refs/tags/{tag}^{{commit}}"),
          "checkout or tag commit is not the event commit")
    base = output("git","rev-parse","refs/remotes/origin/main^{commit}")
    subprocess.run(["git","merge-base","--is-ancestor",sha,base],check=True)
    version = tomllib.loads(Path("crates/cli/Cargo.toml").read_text())["package"]["version"]
    check("v"+version == tag, "binary package version differs from release tag")
    check_run(meta, gh_json(f"actions/runs/{run}/attempts/{attempt}"),
              gh_json(f"actions/runs/{run}/attempts/{attempt}/jobs?per_page=100"),
              gh_json("actions/workflows/release-candidates.yml"))
    out.mkdir(exist_ok=False)
    public = out/"release"; public.mkdir()
    for filename, asset in meta["assets"].items():
        target = public / filename
        with target.open("xb") as file:
            subprocess.run(["gh","api","-H","Accept: application/octet-stream",
                            f"repos/{REPO}/releases/assets/{asset['id']}"],stdout=file,check=True)
        check(target.stat().st_size == asset["size"] and digest(target) == asset["sha256"],
              "downloaded bytes differ from GitHub release asset identity")
    trusted = out/"strict"; trusted.mkdir()
    subprocess.run(["gh","run","download",str(run),"--repo",REPO,"--name",f"strict-brew-candidate-{attempt}",
                    "--dir",trusted],check=True)
    compare_sums(trusted/"SHA256SUMS", public/"SHA256SUMS")
    formula = stable_formula(tag, public)  # checks the exact set, archive shapes and all checksums
    prior=output("git","show",base+":Formula/codeweave.rb")+"\n"
    transition(prior,formula,tag)
    # Do not silently drop hand-edited tap changes made after the release commit.
    check(prior == formula or output("git","rev-parse",sha+":Formula/codeweave.rb")
          == output("git","rev-parse",base+":Formula/codeweave.rb"), "formula changed since the release commit")
    stage=out/"stage";stage.mkdir()
    (stage/"codeweave.rb").write_text(formula)
    (stage/"release.json").write_text(json.dumps(meta,sort_keys=True,indent=2)+"\n")
    with Path(os.environ["GITHUB_OUTPUT"]).open("a") as sink:
        sink.write(f"base={base}\nformula={digest(stage/'codeweave.rb')}\nidentity={digest(stage/'release.json')}\n")


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    group=parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--prepare",type=Path)
    group.add_argument("--recheck",type=Path,help="re-query GitHub metadata without executing the formula")
    opt=parser.parse_args()
    if opt.prepare:
        prepare(opt.prepare)
    else:
        check(current_event() == json.loads(opt.recheck.read_text()), "stable release mutated after verification")


if __name__=="__main__":
    main()
