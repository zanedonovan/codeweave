"""Finite integrity tests. Controlled fixtures here are never release evidence."""
import json
from pathlib import Path
import tempfile
import unittest
import full_local_parity as G

class FullGate(unittest.TestCase):
    def test_exact_attempt_not_same_sha_or_a_renamed_diagnostic(self):
        c='a'*40
        stamp={'repository':'zanedonovan/codeweave','commit':c,'upstream':G.Q.PIN,'run_id':'12','run_attempt':'3'}
        G.verify_stamp(stamp,c,'12','3')
        for d in [{'run_attempt':'2'},{'run_id':'7'},{'upstream':c},{'repository':'other/repo'},{'commit':'b'*40},{'release_gate_pass':True}]:
            with self.subTest(d=d),self.assertRaises(ValueError):G.verify_stamp(stamp|d,c,'12','3')
    def test_source_only_mixed_provider_and_raw_failure_never_confer_success(self):
        sites={('__tests__/one',1):dict(bucket='local-primary',source_sha256='0'*64,title='expected'),
               ('__tests__/two',2):dict(bucket='mixed-provider-local',source_sha256='1'*64,title='mixed'),
               ('__tests__/three',3):dict(bucket='provider-operation',source_sha256='2'*64,title='outside')}
        pair={('__tests__/one',1):{'native_raw':'failed','reference':'passed'}}
        result=G.report(sites,pair)
        self.assertFalse(result['release_gate_pass'])
        self.assertEqual(len(result['sites']),3)
        self.assertEqual(result['counts'],{'bounded-paired-body':1,'provider-outside-local-no-credit':1,'no-current-accepted-pair-in-release-runner':1})
        # A purported all-green one-row universe is still not a verified complete invocation matrix.
        self.assertFalse(G.report({key:sites[key] for key in pair},pair)['release_gate_pass'])
    def test_exact_declarations_reject_unknown_duplicate_or_wrong_portable_title(self):
        sites={('__tests__/one',2):dict(title='example',full_title='Suite example')}
        row=dict(file='one',line=2,title='Suite example',reference=dict(status='passed'),rust=dict(status='failed'))
        self.assertEqual(len(G.link(sites,{'fixture':{'cases':[row]}})),1)
        for cases in [[row,row],[row|{'line':1}],[row|{'title':'WrongGroup example'}],[row|{'title':'other'}],[{k:v for k,v in row.items() if k!='line'}|{'title':'example'}]]:
            with self.subTest(cases=cases),self.assertRaises(ValueError):G.link(sites,{'fixture':{'cases':cases}})
    def test_reject_duplicate_keys_or_symlink_for_evidence(self):
        with tempfile.TemporaryDirectory() as w:
            p=Path(w)/'raw.json';p.write_text('{"pass":false,"pass":true}')
            with self.assertRaises(ValueError):G.read(p)
            p.write_text(json.dumps({'pass':False}));link=p.with_name('other.json');link.symlink_to(p)
            with self.assertRaises(ValueError):G.read(link)
