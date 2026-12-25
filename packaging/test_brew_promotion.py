"""Offline gate tests. Archive headers and GitHub responses are controlled fixtures; no stable release is published."""
import contextlib
import copy
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import brew_promotion as promotion
from release import TARGETS, digest, name, pack, verify
from test_release import fixture_header

ROOT=Path(__file__).resolve().parents[1]
TAG="v0.1.0"
RELEASE_ID=123
SHA="a"*40
HEAD_ONLY='class Codeweave < Formula\n  head "https://github.com/zanedonovan/codeweave.git", branch: "main"\nend\n'


def details(sha, folder=None):
    files=[name(TAG,t) for t in TARGETS]+["SHA256SUMS"]
    return dict(id=RELEASE_ID,tag_name=TAG,draft=False,prerelease=False,published_at="2026-01-01",
                body=f"Draft reviewed\n\nCodeweave-Candidate: 17/1 {sha}",
                assets=[dict(id=i,name=n,state="uploaded",digest="sha256:"+(digest(folder/n) if folder else "b"*64),
                             size=(folder/n).stat().st_size if folder else 123) for i,n in enumerate(files,1)])


def gates(meta):
    wf=dict(id=321,path=promotion.CANDIDATE)
    run=dict(id=17,run_attempt=1,workflow_id=321,path=wf["path"],event="workflow_dispatch",head_sha=meta["sha"],
             head_branch=TAG,status="completed",conclusion="success",repository={"full_name":promotion.REPO},
             head_repository={"full_name":promotion.REPO})
    names=["coverage","source-truth","whole-bodies","full-local-parity","mutation","verify","draft"]+[f"{s} ({r})" for s in ("native","brew-native") for r in TARGETS]
    jobs=dict(total_count=len(names),jobs=[dict(name=n,conclusion="success") for n in names])
    return wf,run,jobs


class StableGate(unittest.TestCase):
    def meta(self, **diff):
        data=details(SHA);data.update(diff)
        return promotion.identity(data,TAG,RELEASE_ID,SHA)
    def test_release_identity_fail_closed(self):
        for diff in [dict(draft=True),dict(prerelease=True),dict(id=RELEASE_ID+1),dict(tag_name="v0.2.0"),
                     dict(published_at=None),dict(body=""),dict(body=(details(SHA)["body"]+"\n")*2)]:
            with self.assertRaises(ValueError):self.meta(**diff)
        for tag in ["v0.1.0-rc.1","v0.1.00","main"]:
            with self.assertRaises(ValueError):promotion.identity(details(SHA),tag,RELEASE_ID,SHA)
    def test_asset_set_and_github_digests(self):
        for update in [dict(id=2),dict(name="../codeweave.rb"),dict(state="new"),dict(size=0),
                       dict(size=promotion.MAX_ARCHIVE+1),dict(digest="")]:
            assets=details(SHA)["assets"];assets[0].update(update)
            with self.assertRaises(ValueError):self.meta(assets=assets)
        with self.assertRaises(ValueError):self.meta(assets=details(SHA)["assets"][:-1])
    def test_same_commit_is_not_the_same_as_a_complete_matching_run(self):
        meta=self.meta();wf,run,jobs=gates(meta);promotion.check_run(meta,run,jobs,wf)
        with self.assertRaises(ValueError):promotion.check_run(meta,run,jobs,dict(id=9,path=wf["path"]))
        for key,val in [("head_sha","b"*40),("event","push"),("head_branch","main"),("run_attempt",2),
                        ("path","different.yml"),("conclusion","failure"),("head_repository",{"full_name":"another/fork"})]:
            with self.assertRaises(ValueError):promotion.check_run(meta,{**run,key:val},jobs,wf)
        for gate in ["coverage","mutation","full-local-parity","draft","native (", "brew-native ("]:
            bad=copy.deepcopy(jobs)
            row=next(x for x in bad["jobs"] if x["name"].startswith(gate))
            row["conclusion"]="skipped"
            with self.assertRaises(ValueError):promotion.check_run(meta,run,bad,wf)
    def test_native_matrices_require_exact_targets_not_four_similar_names(self):
        meta=self.meta();wf,run,jobs=gates(meta)
        for prefix in ("native (","brew-native ("):
            bad=copy.deepcopy(jobs)
            row=next(j for j in bad["jobs"] if j["name"].startswith(prefix))
            row["name"]=prefix+"unrecognized-runner)"
            with self.assertRaisesRegex(ValueError,"incomplete native acceptance"):
                promotion.check_run(meta,run,bad,wf)
    def test_full_scope_cannot_be_substituted_by_old_success(self):
        meta=self.meta();wf,run,jobs=gates(meta)
        for stale in ("old-full-local-parity","whole-bodies"):
            bad=copy.deepcopy(jobs)
            next(j for j in bad["jobs"] if j["name"]=="full-local-parity")["name"]=stale
            with self.assertRaises(ValueError):promotion.check_run(meta,run,bad,wf)
    def test_no_downgrade_and_only_initial_head_only_or_known_formula(self):
        generated='  version "0.1.0"\n...\n'
        start=HEAD_ONLY
        promotion.transition(start,generated,TAG)
        promotion.transition(generated,generated,TAG)
        for text in ['  version "0.2.0"','  version "0.1.0"\nmanual drift',"unknown formula"]:
            with self.assertRaises(ValueError):promotion.transition(text,generated,TAG)

    def test_prepare_real_git_tag_and_archives_then_reject_changed_candidate_bytes(self):
        with tempfile.TemporaryDirectory() as work:
            w=Path(work); src=w/"source";src.mkdir();public=w/"public";cert=w/"cert";binary=w/"native-fixture"
            for t in TARGETS:
                binary.write_bytes(fixture_header(t));binary.chmod(0o755)
                pack(TAG,t,binary,ROOT,public)
            cert.write_text(verify(TAG,public));(public/"SHA256SUMS").write_bytes(cert.read_bytes())
            for p in public.glob("*.sha256"):p.unlink()
            (src/"Formula").mkdir(); (src/"Formula/codeweave.rb").write_text(HEAD_ONLY)
            (src/"crates/cli").mkdir(parents=True)
            (src/"crates/cli/Cargo.toml").write_text('[package]\nversion="0.1.0"\n')
            def git(*args):
                return subprocess.check_output(["git","-C",src,*args],text=True).strip()
            git("init","-q","-b","main");git("add",".")
            git("-c","user.name=t","-c","user.email=t@localhost","commit","-qm","fixture")
            sha=git("rev-parse","HEAD");git("tag",TAG);git("update-ref","refs/remotes/origin/main",sha)
            data=details(sha,public);meta=promotion.identity(data,TAG,RELEASE_ID,sha);wf,run,jobs=gates(meta)
            inputs={f"releases/{RELEASE_ID}":data, "actions/runs/17/attempts/1":run,
                    "actions/runs/17/attempts/1/jobs?per_page=100":jobs,"actions/workflows/release-candidates.yml":wf}
            event=w/"event";event.write_text(json.dumps(dict(action="published",release=data,
                repository=dict(full_name=promotion.REPO,default_branch="main",private=False))))
            env=dict(GITHUB_EVENT_PATH=str(event),GITHUB_REPOSITORY=promotion.REPO,GITHUB_REF_NAME=TAG,
                     GITHUB_SHA=sha,GITHUB_REF="refs/tags/"+TAG,GITHUB_OUTPUT=str(w/"outputs"))
            original=subprocess.run
            def command(argv,**kw):
                if argv[0]!="gh":return original(argv,**kw)
                if argv[1]=="api":
                    oid=int(argv[-1].split("/")[-1]); asset=next(a for a in data["assets"] if a["id"]==oid)
                    kw["stdout"].write((public/asset["name"]).read_bytes())
                elif argv[1:3]==["run","download"]:
                    shutil.copy(cert,Path(argv[-1])/"SHA256SUMS")
                else:raise AssertionError(argv)
            with contextlib.chdir(src), patch.dict(os.environ,env), patch.object(promotion,"gh_json",side_effect=inputs.__getitem__), patch("subprocess.run",side_effect=command):
                promotion.prepare(w/"accepted")
                tested=(w/"accepted/stage/codeweave.rb").read_text()
                self.assertIn('if build.head?',tested);self.assertEqual(tested.count('releases/download/v0.1.0/'),4)
                self.assertIn('STABLE_CLIENT_ASSETS = ',tested)
                self.assertIn('(pkgshare/relative.dirname).install source',tested)
                self.assertIn("formula="+hashlib.sha256(tested.encode()).hexdigest(),(w/"outputs").read_text())
                cert.write_text("changed candidate bytes\n")
                with self.assertRaisesRegex(ValueError,"candidate evidence"):promotion.prepare(w/"blocked")
                self.assertFalse((w/"blocked/stage/codeweave.rb").exists())


if __name__=="__main__":unittest.main()
