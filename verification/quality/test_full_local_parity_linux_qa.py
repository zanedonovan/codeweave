"""One-host QA evidence must remain distinct from all-host release custody."""
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import full_local_parity as G
import whole_body as Q

sys.path.insert(0,str(Q.ROOT/'packaging'))
import linux_qa_attempt as A
from release import pack,name
from test_release import fixture_header


class LinuxBinding(unittest.TestCase):
    def test_exact_mode_and_actual_member(self):
        c='a'*40;t='b'*40;run='12';attempt='2'
        env=dict(GITHUB_EVENT_NAME='push',GITHUB_REF='refs/heads/qa/reference-linux-fixture',GITHUB_REPOSITORY='zanedonovan/codeweave',GITHUB_SHA=c,GITHUB_RUN_ID=run,GITHUB_RUN_ATTEMPT=attempt)
        with tempfile.TemporaryDirectory() as work, patch.dict(os.environ,env), patch.object(Q,'clean_revision'),patch.object(Q,'git',return_value=t.encode()):
            root=Path(work).resolve();incoming=root/'incoming';incoming.mkdir();origin=incoming/('native-linux-qa-2-'+A.TARGET);d=root/'assets';cli=root/'codeweave';payload=fixture_header(A.TARGET);cli.write_bytes(payload)
            tag='v0.1.0';identity=A.identity(c,t,run,attempt)
            pack(tag,A.TARGET,cli,Q.ROOT,origin);A.produce(tag,origin,cli,identity,Q.ROOT);A.collect(tag,incoming,d,identity,Q.ROOT)
            archive=d/name(tag,A.TARGET);manifest=d/A.MANIFEST;stamp=d/A.STAMP;raw=stamp.read_bytes();data=json.loads(raw);line=manifest.read_bytes()
            bound=Q.bind_linux_qa_archive(archive,manifest,cli,c,run,attempt);self.assertEqual(bound['scope'],Q.QA_SCOPE);self.assertEqual(bound['member_sha256'],Q.digest(cli))
            with self.assertRaises(ValueError):Q.bind_archive(archive,manifest,cli)
            for variable,value in [('GITHUB_EVENT_NAME','workflow_dispatch'),('GITHUB_RUN_ATTEMPT','3'),('GITHUB_REF','refs/heads/qa/reference-old')]:
                with self.subTest(variable=variable),patch.dict(os.environ,{variable:value}),self.assertRaises(ValueError):Q.bind_linux_qa_archive(archive,manifest,cli,c,run,attempt)
            for field,value in [('commit','c'*40),('tree','d'*40),('scope','release'),('member_sha256','0'*64)]:
                stamp.write_text(json.dumps(data|{field:value}))
                with self.subTest(field=field),self.assertRaises(ValueError):Q.bind_linux_qa_archive(archive,manifest,cli,c,run,attempt)
            stamp.write_bytes(raw);cli.write_bytes(b'wrong member')
            with self.assertRaises(ValueError):Q.bind_linux_qa_archive(archive,manifest,cli,c,run,attempt)
            cli.write_bytes(payload);manifest.write_bytes(line+line)
            with self.assertRaises(ValueError):Q.bind_linux_qa_archive(archive,manifest,cli,c,run,attempt)

    def test_cross_mode_partial_never_accepts_qa_as_release(self):
        with tempfile.TemporaryDirectory() as w:
            folder=Path(w);c='a'*40;binding={'scope':Q.QA_SCOPE,'member_sha256':'b'*64};prov={'qualification':Q.QA_SCOPE,'candidate_commit':c,'release_member':binding,'cli_sha256':'b'*64}
            (folder/'candidate-run.json').write_text(json.dumps(dict(repository='zanedonovan/codeweave',commit=c,upstream=Q.PIN,run_id='12',run_attempt='2')));(folder/'provenance.json').write_text(json.dumps(prov))
            with self.assertRaisesRegex(ValueError,'subset not measured'):G.partial(folder,None,c,binding,'12','2')
            strict={'member_sha256':'b'*64};(folder/'provenance.json').write_text(json.dumps(prov|{'release_member':strict}))
            with self.assertRaisesRegex(ValueError,'subset not measured'):G.partial(folder,None,c,strict,'12','2',linux_qa=True)
