"""Portable source/identity validation controls; no Actions, network or child launch."""
import copy
import json
import re
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import hosted_descriptor_lifecycle as H


class HostedDescriptorQA(unittest.TestCase):
    def setUp(self):
        self.commit = "a" * 40
        self.chosen = dict(run_id="12", attempt="3", artifact_id="45", member_sha="b"*64)
        self.branch = "qa/reference-linux-fixture"
        self.run = dict(id=12, run_attempt=3, path=H.WORKFLOW, event="push",
                        head_sha=self.commit, head_branch=self.branch, status="completed",
                        repository={"full_name": H.REPO}, head_repository={"full_name": H.REPO},
                        conclusion="failure")  # Raw parity may be red; producer jobs must pass.
        jobs = [dict(name=x, run_id=12, head_sha=self.commit, status="completed",
                     conclusion="success") for x in ("native (x86_64-unknown-linux-gnu)", "verify")]
        self.jobs = {"jobs": jobs, "total_count": len(jobs)}
        self.artifact = dict(id=45, name="verified-linux-qa-candidate-3", expired=False,
                             size_in_bytes=1000, workflow_run={"id":12, "head_sha":self.commit,
                                                              "head_branch":self.branch})

    def test_explicit_push_route_and_manual_refuse_other_scope(self):
        ref = H.PREFIX + "-".join(self.chosen[k] for k in H.KEYS)
        self.assertEqual(H.select("push", ref, {}), self.chosen)
        self.assertEqual(H.select("workflow_dispatch", "refs/heads/main", self.chosen), self.chosen)
        for event, path, selected in (
            ("push", "refs/heads/main", self.chosen), ("push", "refs/tags/v0.1.0", self.chosen),
            ("push", ref+"/nested", {}), ("pull_request", ref, {}),
            ("workflow_dispatch", "refs/tags/v0.1.0", self.chosen),
            ("workflow_dispatch", "refs/heads/main", {**self.chosen,"artifact_id":"1;bad"}),
        ):
            with self.assertRaises(ValueError):
                H.select(event, path, selected)

    def test_producer_exact_attempt_and_independent_digest_selection(self):
        self.assertEqual(H.validate_producer(self.chosen,self.commit,self.run,self.jobs,self.artifact),self.chosen)
        for key, value in (("id",13),("run_attempt",4),("path",".github/workflows/foreign.yml"),
                           ("event","workflow_dispatch"),("head_sha","c"*40),("status","in_progress"),
                           ("head_branch","main"),("repository",{"full_name":"other/repo"})):
            with self.assertRaises(ValueError):
                H.validate_producer(self.chosen,self.commit,{**self.run,key:value},self.jobs,self.artifact)
        for key, value in (("id",46),("name","verified-native-candidates-3"),("expired",True),
                           ("size_in_bytes",H.ARTIFACT_LIMIT+1),("workflow_run",{"id":99,"head_sha":self.commit,"head_branch":self.branch})):
            with self.assertRaises(ValueError):
                H.validate_producer(self.chosen,self.commit,self.run,self.jobs,{**self.artifact,key:value})
        for case in ("red", "extra-native", "truncated"):
            jobs=copy.deepcopy(self.jobs)
            if case=="red": jobs["jobs"][1]["conclusion"]="failure"
            elif case=="extra-native":
                jobs["jobs"].append({**jobs["jobs"][0],"name":"native (macos)"});jobs["total_count"]+=1
            else: jobs["total_count"]+=1
            with self.assertRaises(ValueError):
                H.validate_producer(self.chosen,self.commit,self.run,jobs,self.artifact)

    def test_js_safe_integer_selection_and_producer_ids(self):
        for key in ("run_id", "attempt", "artifact_id"):
            self.assertEqual(H.identity({**self.chosen,key:str(H.MAX_SAFE_INTEGER)})[key],
                             str(H.MAX_SAFE_INTEGER))
            for invalid in ("9007199254740992", "0", "01", "99999999999999999999"):
                with self.assertRaises(ValueError):
                    H.identity({**self.chosen,key:invalid})

    def test_early_metadata_archive_and_download_refusals_never_claim_child(self):
        with tempfile.TemporaryDirectory() as root:
            work=Path(root)
            H.rejected(work,"producer-metadata",ValueError("synthetic refused"))
            data=json.loads((work/"terminal.json").read_text())
            self.assertEqual(data["phase"],"producer-metadata")
            self.assertFalse(data["child_attempted"] or data["child_observed"] or data["release_gate_pass"])
            self.assertNotIn("ownership",data)
            # Later always-run workflow step must not replace the exact prior receipt.
            before=(work/"terminal.json").read_bytes()
            H.early_terminal(work,{"select":"success","metadata":"failure","download":"skipped","lifecycle":"skipped"})
            self.assertEqual((work/"terminal.json").read_bytes(),before)
        with tempfile.TemporaryDirectory() as root:
            work=Path(root)
            H.early_terminal(work,{"select":"success","metadata":"success","download":"failure","lifecycle":"skipped"})
            data=json.loads((work/"terminal.json").read_text())
            self.assertEqual(data["phase"],"download")
            self.assertFalse(data["child_attempted"] or data["child_observed"])
        with tempfile.TemporaryDirectory() as root:
            work=Path(root)
            H.early_terminal(work,{"select":"success","metadata":"success","download":"success","lifecycle":"failure"})
            data=json.loads((work/"terminal.json").read_text())
            self.assertEqual(data["phase"],"lifecycle-receipt-missing")
            self.assertNotIn("child_attempted",data)  # Unknown, not a proven absence.
            self.assertFalse(data["child_observed"])
        with tempfile.TemporaryDirectory() as root:
            work=Path(root)
            with self.assertRaisesRegex(ValueError,"successful lifecycle step has no actual terminal"):
                H.early_terminal(work,{"select":"success","metadata":"success","download":"success","lifecycle":"success"})
            data=json.loads((work/"terminal.json").read_text())
            self.assertEqual(data["phase"],"lifecycle-receipt-missing")
            self.assertEqual(data["status"],"rejected")
            self.assertNotIn("child_attempted",data)
            self.assertFalse(data["child_observed"] or data["release_gate_pass"])
        with tempfile.TemporaryDirectory() as root:
            work=Path(root)
            with patch.object(H,"source_fence",return_value=("c"*40,{})), patch.object(H,"prepared"), \
                 patch.object(H.A,"prepare",side_effect=ValueError("synthetic rejected archive")), \
                 patch.object(H.C,"bounded_control") as child:
                with self.assertRaises(ValueError):
                    H.execute(work,work/"assets",self.commit,self.chosen)
                child.assert_not_called()
            data=json.loads((work/"terminal.json").read_text())
            self.assertEqual(data["phase"],"archive-verification")
            self.assertFalse(data["child_attempted"] or data["child_observed"])
            self.assertNotIn("ownership",data)

    def test_namespace_and_actual_result_binding(self):
        host="net:[12]"; member=self.chosen["member_sha"]; runner="c"*64
        before={"links":["lo"],"routes":[]}; after={"links":["lo"],"routes":[{"dev":"lo","dst":"127.0.0.1"}]}
        result=dict(subject_sha256=member,harness_sha256=runner,checks=H.expected_checks(),
                    vendor_clients_invoked=False,model_or_login=False,operational_94_credit=0,raw_original_credit=0)
        data=dict(host_namespace=host,network_namespace="net:[13]",local_control=True,
                  capabilities_dropped=True,runner_rc=0,before=before,ready=after,after=after,result=result)
        self.assertEqual(H.validate_result(data,host,member,runner),result)
        for key, value in (("network_namespace",host),("local_control",False),
                           ("capabilities_dropped",False),("after",before),("runner_rc",1),
                           ("before",{"links":["lo","eth0"],"routes":[]})):
            with self.assertRaises(ValueError):
                H.validate_result({**data,key:value},host,member,runner)
        for key,value in (("subject_sha256","d"*64),("harness_sha256","e"*64),("checks",[]),
                          ("operational_94_credit",1),("raw_original_credit",1),("model_or_login",True)):
            with self.assertRaises(ValueError):
                H.validate_result({**data,"result":{**result,key:value}},host,member,runner)

    def test_runner_temp_context_is_step_scoped_even_on_early_failure(self):
        # Official GitHub context availability excludes runner from jobs.<id>.env,
        # but permits it in steps.env and steps.with. This is a focused contract
        # on this tracked workflow, not a generic YAML or service linter.
        workflow=(H.ROOT/".github/workflows/descriptor-lifecycle-qa.yml").read_text()
        job_header, steps = workflow.split("    steps:\n", 1)
        self.assertNotRegex(job_header, r"\$\{\{[^}]*\brunner(?:\.|\[)")
        self.assertNotIn("QA_RECORD:", job_header)
        self.assertNotIn("QA_ASSETS:", job_header)
        blocks = re.split(r"(?m)^      - ", steps)[1:]
        record = "QA_RECORD: ${{ runner.temp }}/descriptor-qa-record"
        assets = "QA_ASSETS: ${{ runner.temp }}/descriptor-qa-assets"
        def step(marker):
            found=[b for b in blocks if marker in b]
            self.assertEqual(len(found),1)
            return found[0]
        for marker in ("id: selection", "id: metadata", "id: lifecycle",
                       "name: Preserve early acquisition refusal"):
            self.assertIn("          "+record+"\n",step(marker))
        self.assertIn("          "+assets+"\n",step("id: lifecycle"))
        self.assertIn("path: ${{ runner.temp }}/descriptor-qa-assets",step("id: download"))
        fallback=step("name: Preserve early acquisition refusal")
        self.assertIn("if: always()",fallback)
        upload=step("uses: actions/upload-artifact@")
        self.assertIn("if: always()",upload)
        for filename in ("selection.json","terminal.json","namespace.stdout","namespace.stderr"):
            self.assertIn("${{ runner.temp }}/descriptor-qa-record/"+filename,upload)
        self.assertNotIn("env.QA_RECORD",workflow)
        self.assertNotIn("env.QA_ASSETS",workflow)

    def test_standalone_workflow_does_not_modify_release_routes(self):
        workflow=(H.ROOT/".github/workflows/descriptor-lifecycle-qa.yml").read_text()
        self.assertIn("branches: ['qa/client-descriptor-*']",workflow)
        self.assertIn("actions: read",workflow)
        self.assertIn("contents: read",workflow)
        self.assertIn("artifact-ids:",workflow)
        self.assertNotIn("sudo",workflow)
        self.assertNotIn("continue-on-error",workflow)
        release=(H.ROOT/".github/workflows/release-candidates.yml").read_text()
        stable=(H.ROOT/".github/workflows/promote-brew.yml").read_text()
        self.assertNotIn("descriptor-lifecycle-qa",release+stable)
        self.assertNotIn("qa/client-descriptor-",release+stable)


if __name__=="__main__":
    unittest.main()
