"""Synthetic custody and actual bounded wrapper controls, never hosted qualification."""
import copy
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch, Mock

import hosted_interface_diagnostic as H

class HostedInterfaceDiagnostic(unittest.TestCase):
    def test_owned_real_children_allow_empty_output_logs(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work).resolve();out=root/'logs';out.mkdir()
            exe=Path(sys.executable).resolve(strict=True)
            H.C.enter_subreaper()
            owned=H.Owned(out)
            cases=[
                ("import sys; sys.stdout.buffer.write(b'compiler\\n')",b'compiler\n',b''),
                ("import sys; sys.stderr.buffer.write(b'diagnostic\\n')",b'',b'diagnostic\n'),
                ("pass",b'',b''),
            ]
            for n,(code,want_out,want_err) in enumerate(cases,1):
                argv=[str(exe),'-I','-S','-c',code]
                self.assertEqual(owned.run(argv,root,{'PATH':'/usr/bin:/bin'},role='observer'),want_out)
                H.C.require_childless()
                row=H.read_json(out/'children.json')[-1]
                self.assertEqual(row['argv'],argv)
                for suffix,want in [('stdout',want_out),('stderr',want_err)]:
                    self.assertEqual((out/f'{n:03}.{suffix}').read_bytes(),want)
                    self.assertEqual(row[suffix+'_bytes'],len(want))
                    self.assertEqual(row[suffix+'_sha256'],hashlib.sha256(want).hexdigest())
                rec=row['ownership']
                self.assertEqual(rec['actual_rc'],0)
                self.assertTrue(rec['ownership_verified'] and rec['owned_drain'])
                self.assertFalse(rec['timed_out'] or rec['adopted'])
            self.assertEqual(len(owned.rows),3)
            self.assertEqual(owned.total,sum(len(a)+len(b) for _,a,b in cases))
            self.assertEqual(owned.actual,[])
            with self.assertRaises((ValueError,TypeError)):
                owned.run([str(exe),'-I','-S','-c','pass'],root,{'PATH':'/usr/bin:/bin'},role='sdk')
            H.C.require_childless()
            self.assertEqual(owned.actual,[]) # do NOT treat empty output as JSON success
            with self.assertRaisesRegex(ValueError,'owned diagnostic command rejected'):
                owned.run([str(exe),'-I','-S','-c','raise SystemExit(7)'],root,{'PATH':'/usr/bin:/bin'},role='observer')
            self.assertEqual(owned.rows[-1]['ownership']['actual_rc'],7)
            H.C.require_childless()

    def test_empty_output_log_does_not_relax_qa_artifact_custody(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work).resolve();p=root/'empty';p.touch()
            digest=hashlib.sha256(b'').hexdigest()
            self.assertEqual(H.L.held_output_log(p,1,0,retain=True),(digest,b''))
            self.assertEqual(H.L.held_output_log(p,1,0),(digest,None))
            for fn in (H.L.held_digest,H.L.read_bytes):
                with self.assertRaisesRegex(ValueError,'QA artifact exceeds byte bound'):fn(p,1)
            with self.assertRaisesRegex(ValueError,'diagnostic output size changed'):
                H.L.held_output_log(p,1,1)
            for name in ('symlink','hardlink','fifo'):
                x=root/name
                if name=='symlink':x.symlink_to(p)
                elif name=='hardlink':os.link(p,x)
                else:os.mkfifo(x)
                with self.subTest(name=name),self.assertRaises(ValueError):
                    H.L.held_output_log(x,1,0)
                x.unlink()
            p.write_bytes(b'xy')
            with self.assertRaisesRegex(ValueError,'QA artifact exceeds byte bound'):
                H.L.held_output_log(p,1,2)
            # actual same-descriptor identity change remains rejection, cover via existing custody directly
            p.write_bytes(b'')
            with self.assertRaisesRegex(ValueError,'QA artifact changed while reading'):
                with H.L.custody.held_regular(p,1,allow_empty=True) as stream:
                    self.assertEqual(list(H.L.custody.chunks(stream)),[])
                    p.write_bytes(b'x')

    def artifact(self,exe):
        root=H.Q.ROOT
        return dict(reason='compiler-artifact',target=dict(name=H.EXAMPLE,kind=['example'],crate_types=['bin'],src_path=str(root/H.SOURCE)),
                    profile=dict(opt_level='3',test=False),manifest_path=str(root/'crates/core/Cargo.toml'),
                    executable=str(exe),package_id=f"path+{(root/'crates/core').as_uri()}#cg-core@0.1.0",features=['verification-probes'])
    def test_exact_cargo_role_and_wrong_substitutions(self):
        with tempfile.TemporaryDirectory() as work:
            exe=Path(work)/'release/examples'/H.EXAMPLE
            artifact=self.artifact(exe);done={'reason':'build-finished','success':True}
            encode=lambda rows:('\n'.join(map(json.dumps,rows))+'\n').encode()
            self.assertEqual(H.cargo_record(encode([artifact,done]),H.Q.ROOT,exe)['features'],['verification-probes'])
            for mode in ('duplicate','wrong-name','wrong-kind','wrong-crate','wrong-source','wrong-manifest','wrong-exe','wrong-package','wrong-feature','wrong-profile','test-profile','failed','missing-end'):
                row=copy.deepcopy(artifact);tail=dict(done);rows=[row,tail]
                if mode=='duplicate':rows.insert(0,row)
                elif mode=='wrong-name':row['target']['name']='portable_body_probe'
                elif mode=='wrong-kind':row['target']['kind']=['bin']
                elif mode=='wrong-crate':row['target']['crate_types']=['lib']
                elif mode=='wrong-source':row['target']['src_path']=str(H.Q.ROOT/'crates/extract/examples/portable_body_probe.rs')
                elif mode=='wrong-manifest':row['manifest_path']=str(H.Q.ROOT/'crates/extract/Cargo.toml')
                elif mode=='wrong-exe':row['executable']=str(exe.parent/'other')
                elif mode=='wrong-package':row['package_id']='path+file:///wrong#cg-core@0.1.0'
                elif mode=='wrong-feature':row['features']=[]
                elif mode=='wrong-profile':row['profile']['opt_level']='0'
                elif mode=='test-profile':row['profile']['test']=True
                elif mode=='failed':tail['success']=False
                else:rows.pop()
                with self.subTest(mode=mode),self.assertRaises(ValueError):H.cargo_record(encode(rows),H.Q.ROOT,exe)
            with self.assertRaises(ValueError):H.distinct_probe('5'*64,{'member_sha256':'5'*64})
            H.distinct_probe('6'*64,{'member_sha256':'5'*64})
    def test_producer_copy_rejects_alias_and_consumer_hardlink(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);p=root/'release/examples'/H.EXAMPLE;p.parent.mkdir(parents=True);p.write_bytes(b'authored SDK bytes')
            os.link(p,root/'cargo-hardlink')
            dest=root/'held';digest=H.copy_probe(p,dest,p)
            self.assertEqual(digest,H.Q.digest(dest))
            alias=root/'producer-alias';alias.symlink_to(p)
            with self.assertRaises(ValueError):H.copy_probe(alias,root/'other',p)
            os.link(dest,root/'consumer-hardlink')
            with self.assertRaises(ValueError):H.L.held_digest(dest,H.PROBE_LIMIT)
    def test_ancestor_and_home_cargo_config_refused(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);source=root/'nested'/'source';source.mkdir(parents=True)
            home=root/'cargo-home';home.mkdir()
            # Limit the test's ancestor set to actual current paths with no unreviewed config.
            self.assertIn(str(root/'.cargo'),H.cargo_config_fence(source,home))
            for parent in (root,source.parent,source):
                d=parent/'.cargo';d.mkdir()
                p=d/'config.toml';p.write_text('[build]\n')
                with self.assertRaises(ValueError):H.cargo_config_fence(source,home)
                p.unlink();d.rmdir()
            alien=root/'alien';alien.mkdir();(source/'.cargo').symlink_to(alien)
            with self.assertRaises(ValueError):H.cargo_config_fence(source,home)
            (source/'.cargo').unlink()
            (home/'config').symlink_to(root/'nonexistent')
            with self.assertRaises(ValueError):H.cargo_config_fence(source,home)

    def test_bounded_wrapper_real_stdin_and_refusal(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);p=root/'in';p.write_bytes(b'authored payload')
            exe=Path(sys.executable).resolve(strict=True)
            argv=[str(exe),'-I','-S',str(H.WRAPPER),'1048576',str(p),'--',str(exe),'-I','-S','-c','import sys; sys.stdout.buffer.write(sys.stdin.buffer.read())']
            cp=subprocess.run(argv,cwd=root,capture_output=True,timeout=10)
            self.assertEqual((cp.returncode,cp.stdout),(0,b'authored payload'))
            cp=subprocess.run(argv,cwd=root,capture_output=True,timeout=10,preexec_fn=lambda:os.close(0))
            self.assertEqual((cp.returncode,cp.stdout),(0,b'authored payload'))
            os.link(p,root/'hardlink')
            cp=subprocess.run(argv,cwd=root,capture_output=True,timeout=10)
            self.assertNotEqual(cp.returncode,0);self.assertIn(b'unsafe bounded stdin',cp.stderr)
    def test_observer_rejects_wrong_role_before_any_call(self):
        with tempfile.TemporaryDirectory() as work:
            w=Path(work);cwd=w/'observer';cwd.mkdir();(cwd/'home').mkdir();cli=w/'cli';graph=w/'sdk';up=w/'up';node=w/'node';owned=Mock()
            env={k:'1' for k in ('PATH','HOME','XDG_CONFIG_HOME','NO_COLOR','LLVM_PROFILE_FILE','SPANNERCG_NO_UPDATE_CHECK','DO_NOT_TRACK','SPANNERCG_NO_WATCHDOG','SPANNERCG_NO_DAEMON','SPANNERCG_KERNEL','SPANNERCG_NO_WATCH','SPANNERCG_WORKERS')}
            env.update(PATH='/usr/bin:/bin',HOME=str(cwd/'home'),XDG_CONFIG_HOME=str(cwd/'home'),LLVM_PROFILE_FILE='/dev/null',SPANNERCG_KERNEL='0')
            invoke=H.invoke_observer(owned,cli,graph,up,node,w)
            for args,inp in (([str(graph),'callGraph',str(cwd/'warm.db'),'controlled'],b'{"id":"a","depth":2}'),
                             ([str(cli),'--db',str(w/'foreign.db'),'--repo','controlled','--json','index',str(cwd/'src')],None),
                             ([str(cli),'--db',str(cwd/'warm.db'),'--repo','controlled','--json','delete','a'],None),
                             ([str(node),str(H.SELECTOR),str(up),'--other'],None)):
                with self.assertRaises(ValueError):invoke(args,cwd,env,inp)
            owned.run.assert_not_called()
            owned.run.return_value=b'{"result":{"roots":["wrong"]}}'
            with self.assertRaises(ValueError):invoke([str(graph),'callGraph',str(cwd/'warm.db'),'controlled'],cwd,env,b'{"id":"right","depth":1}')
    def test_legacy_exit_member_and_disposition_binding_synthetic(self):
        with tempfile.TemporaryDirectory() as work:
            r=Path(work);(r/'measurements').mkdir();(r/'source-truth').mkdir()
            stamp={'commit':'7'*40};archive=r/'archive';cli=r/'cli';archive.write_bytes(b'archive');cli.write_bytes(b'CLI')
            (r/'candidate.commit').write_text(stamp['commit']+'\n')
            for n in ('linux-qa.SHA256SUMS','linux-qa-producer.json'):(r/n).write_bytes(b'held bytes')
            member={'archive_sha256':H.Q.digest(archive),'member_sha256':H.Q.digest(cli),'checksum_manifest_sha256':H.Q.digest(r/'linux-qa.SHA256SUMS'),'producer_stamp_sha256':H.Q.digest(r/'linux-qa-producer.json')}
            (r/'candidate-digests.txt').write_text(f"{member['archive_sha256']}  {archive}\n{member['member_sha256']}  {cli}\n")
            for n in ('raw-exit-code','legacy-exit-code'):(r/n).write_bytes(b'1\n')
            plan=H.interface_plan()
            dump=lambda p,x:p.write_text(json.dumps(x))
            dump(r/'measurements/manifest.json',{'binary_sha256':member['member_sha256'],'reference':H.Q.PIN})
            row=dict(test=plan['test'],suite=plan['suite'],files=plan['inputs'],port='indexed',reference='indexed',**{k:{} for k in plan['reference_domains']})
            for name in H.V.SETS:dump(r/'measurements'/name,{'cases':[row] if name==plan['bundle'] else []})
            decision={'source_truth_pass':False,'raw_inclusion_pass':False}
            for n in ('static.json','public-cli.json','navigation-controls.json'):dump(r/'source-truth'/n,{})
            dump(r/'source-truth/additional-source-controls.json',{'cases':[{'id':plan['id']}]})
            dump(r/'source-truth/decision.json',decision)
            with patch.object(H.S,'evaluate',return_value=decision):
                passed=H.legacy_fence(r,member,stamp,archive,cli)
                self.assertEqual(len(passed[2]),1)
                for name in ('candidate.commit','candidate-digests.txt','raw-exit-code','legacy-exit-code','linux-qa.SHA256SUMS','linux-qa-producer.json','measurements/manifest.json','source-truth/decision.json'):
                    p=r/name;old=p.read_bytes();p.write_bytes(b'changed')
                    with self.subTest(name=name),self.assertRaises((ValueError,TypeError,KeyError)):H.legacy_fence(r,member,stamp,archive,cli)
                    p.write_bytes(old)
                self.assertEqual(H.legacy_fence(r,member,stamp,archive,cli),passed)
    def test_optional_failure_retains_legacy_bytes(self):
        with tempfile.TemporaryDirectory() as work, patch.dict(os.environ,{'RUNNER_TEMP':work}):
            root=Path(work);out=root/'source-qualified-interface';out.mkdir()
            legacy=root/'reference-evidence';legacy.mkdir()
            (legacy/'raw-exit-code').write_bytes(b'1\n');(legacy/'legacy-exit-code').write_bytes(b'1\n')
            (out/'preflight-exit-code').write_bytes(b'0\n');(out/'toolchain-exit-code').write_bytes(b'7\n')
            a=SimpleNamespace(out=out)
            self.assertEqual(H.run(a),1)
            terminal=H.read_json(out/'terminal.json')
            self.assertEqual(terminal['status'],'rejected')
            self.assertFalse(terminal['release_qualified']);self.assertFalse(terminal['full_v2_qualified'])
            self.assertEqual(terminal['new_raw_credit'],0)
            for name in ('raw-exit-code','legacy-exit-code'):self.assertEqual((legacy/name).read_bytes(),b'1\n')

    def test_legacy_workflow_preserves_failure_and_separate_optional_artifact(self):
        s=(H.Q.ROOT/'.github/workflows/release-candidates.yml').read_text()
        start=s.index('      - name: Require independent source truth and every other exact reference inclusion')
        end=s.index('  whole-bodies:',start);part=s[start:end]
        legacy,optional=part.split('      - name: Optional current interface dispatch diagnostic')
        self.assertIn('exit "$rc"',legacy);self.assertIn('legacy-exit-code',legacy)
        self.assertNotIn('continue-on-error',legacy)
        self.assertIn('name: qa-linux-exact-reference-',legacy)
        self.assertIn("steps.legacy.outcome == 'failure'",optional)
        self.assertIn("startsWith(github.ref, 'refs/heads/qa/reference-linux-')",optional)
        self.assertIn('continue-on-error: true',optional)
        self.assertIn('qa-linux-source-qualified-interface-',optional)
        self.assertNotIn('path: ${{ runner.temp }}/reference-evidence',optional)

if __name__=='__main__':unittest.main()
