"""Finite integrity tests. Controlled fixtures here are never release evidence."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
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
        pair={('__tests__/one',1):{'profile':'extraction-bodies','native_raw':'failed','reference':'passed'}}
        result=G.report(sites,pair)
        self.assertFalse(result['release_gate_pass'])
        self.assertEqual(len(result['sites']),3)
        self.assertEqual(result['subject_counts']['candidate-library-probe'],{'paired':1,'raw_green':0,'raw_red':1})
        self.assertEqual(result['subject_counts']['packaged-cli'],{'paired':0,'raw_green':0,'raw_red':0})
        self.assertEqual(result['counts'],{'bounded-paired-body':1,'provider-outside-local-no-credit':1,'no-current-accepted-pair-in-release-runner':1})
        # A purported all-green one-row universe is still not a verified complete invocation matrix.
        self.assertFalse(G.report({key:sites[key] for key in pair},pair)['release_gate_pass'])
    def test_four_distinct_subject_counters_conserve_pairs(self):
        sites={('__tests__/case',i):dict(bucket='local-primary',source_sha256='0'*64,title='expected') for i in range(1,5)}
        profiles=('portable-bodies','extract-synthetic-runtime-library-probe','route-synthetic-runtime-route-probe','graph-navigation-mixed-runtime-archive-graph-probe')
        observed={k:dict(profile=p,native_raw='failed' if k[1]==3 else 'passed',reference='passed') for k,p in zip(sites,profiles)}
        counts=G.report(sites,observed)['subject_counts']
        self.assertEqual(counts['packaged-cli'],{'paired':1,'raw_green':1,'raw_red':0})
        self.assertEqual(counts['candidate-library-probe'],{'paired':1,'raw_green':1,'raw_red':0})
        self.assertEqual(counts['candidate-route-probe'],{'paired':1,'raw_green':0,'raw_red':1})
        self.assertEqual(counts['mixed-archive-graph-probe'],{'paired':1,'raw_green':1,'raw_red':0})
        self.assertFalse(G.report(sites,observed)['release_gate_pass'])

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

    def test_reference_build_failure_is_not_an_authority_or_global_stop(self):
        with tempfile.TemporaryDirectory() as work:
            path=Path(work)/'build.json';complete={'status':'complete'};path.write_text(json.dumps(complete))
            result={};self.assertEqual(G.reference_build_input(path,0,result),complete);self.assertEqual(result['reference_build_launcher_rc'],0)
            for rc in (None,1,7,143):
                result={};self.assertIsNone(G.reference_build_input(path,rc,result));self.assertEqual(result['rejected_reference_build'],complete);self.assertEqual(result['reference_build_launcher_rc'],rc)
            for receipt in ({'status':'rejected','error':'compile failed'},[],'wrong'):
                path.write_text(json.dumps(receipt));result={};self.assertIsNone(G.reference_build_input(path,0,result));self.assertEqual(result['rejected_reference_build'],receipt)
            path.unlink();result={};self.assertIsNone(G.reference_build_input(path,7,result));self.assertIn('reference_build_error',result)

    def test_rejected_sync_keeps_prior_and_later_navigation_pair(self):
        prior=('__tests__/prior',1);later=('__tests__/later',2)
        sites={k:dict(bucket='local-primary',source_sha256='0'*64,title='expected') for k in (prior,later)}
        pair={prior:{'profile':'portable-bodies','native_raw':'passed','reference':'passed'}};extra={later:{'profile':'navigation-runtime-archive','native_raw':'failed','reference':'passed','invocations':[{}]}}
        result={};navigation={'report':{'cases':[{'native':{'status':'failed'}}]}}
        with patch.object(G.fresh_sync,'measure',side_effect=RuntimeError('sync rejected')),patch.object(G.fresh_navigation,'measure',return_value=navigation),patch.object(G.fresh_navigation,'validate',return_value=extra):
            accepted=G.collect_local_shards(None,None,{}, {},sites,pair,result)
        self.assertEqual(accepted,pair|extra);self.assertEqual(set(pair),{prior});self.assertEqual(result['fresh_sync_workspace_error'],'sync rejected');self.assertEqual(result['bounded_paired_declarations'],2);self.assertFalse(result['release_gate_pass'])
