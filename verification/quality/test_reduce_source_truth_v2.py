"""Synthetic custody parser tests; optional actual retained receipt tests."""
import copy
import json
import os
from pathlib import Path
import shutil
import tempfile
import unittest

import reduce_source_truth_v2 as reducer
from source_truth import evaluate as legacy_evaluate


def write(path,value):
    path.write_text(json.dumps(value,indent=2)+'\n');return reducer.digest(path)


class CustodyUnitTests(unittest.TestCase):
    def manifest(self,root):
        roles={}
        for role in reducer.ROLES:
            folder=root/role;folder.mkdir()
            roles[role]={'directory':role,'terminal_sha256':write(folder/'terminal.json',{'unit_role':role})}
        path=root/'manifest.json';data={'schema':reducer.SCHEMA,'receipts':roles,'recorded_inputs':{},
            'observer_producers':{role:{'driver':'driver.py','observer':'observer.py'} for role in ('interface','event')},
            'reference_roots':{'legacy':'old-ref','event':'event-ref'},'product_checkout':'product','evaluator_inputs':{}}
        return path,data

    def test_relative_manifest_relocates_without_rewriting(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)/'bundle';root.mkdir();path,data=self.manifest(root);sha=write(path,data)
            relocated=root.with_name('relocated');shutil.move(root,relocated)
            m=reducer.Manifest(relocated/path.name,sha)
            self.assertEqual(m.terminal('legacy'),{'unit_role':'legacy'})
            self.assertEqual(m.folder('event'),relocated/'event')
            with self.assertRaises(ValueError):reducer.Manifest(relocated/path.name,'0'*64)

    def test_terminal_tamper_role_alias_and_relative_escape(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);path,data=self.manifest(root);sha=write(path,data)
            (root/'event/terminal.json').write_text('{}')
            with self.assertRaises(ValueError):reducer.Manifest(path,sha)
            data['receipts']['event']=dict(data['receipts']['legacy']);sha=write(path,data)
            with self.assertRaises(ValueError):reducer.Manifest(path,sha)
            data['receipts']['event']['directory']='../escape';sha=write(path,data)
            with self.assertRaises(ValueError):reducer.Manifest(path,sha)

    def test_duplicate_keys_and_symlink_escape(self):
        with self.assertRaises(ValueError):reducer.parse(b'{"schema":1,"schema":2}')
        for name in ('../escape','x/../y','/root','a//b','a\\b','.'):
            with self.subTest(name=name),self.assertRaises(ValueError):reducer.safe_relative(name)
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);dir=root/'a';dir.mkdir();(dir/'x').write_text('x');(root/'linked').symlink_to(dir,target_is_directory=True)
            with self.assertRaises(ValueError):reducer.leaf(root,'linked/x')

    def test_owned_receipt_logs_and_adoption(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);row={'label':'test-unit','actual_rc':0,'guard':None,'owned_drain':True,'ownership_qualified':True,'adopted':[]}
            for ext in ('stdout','stderr','samples.jsonl'):
                p=root/('test-unit.'+ext);p.write_text(ext);row['samples_sha256' if ext=='samples.jsonl' else ext+'_sha256']=reducer.digest(p)
                if ext!='samples.jsonl':row[ext+'_bytes']=p.stat().st_size
            write(root/'test-unit.child.json',row);reducer.guard_receipt(root,row,0)
            changed={**row,'adopted':[{'pid':1}]}
            with self.assertRaises(ValueError):reducer.guard_receipt(root,changed,0)
            (root/'test-unit.stdout').write_text('corrupt')
            with self.assertRaises(ValueError):reducer.guard_receipt(root,row,0)

    def test_public_and_lifecycle_outputs_must_be_actual(self):
        walk={'root':'unit','revision':'rev'};publish={'published':True};noop={'published':False}
        observation={'snapshots':{'literal':{'audit':{'walk_replies':[{'tool':'callees','response':walk}],
            'lifecycle':{'publish':publish,'fresh':publish,'no_op':noop}}}}}
        actual=[(1,['cli','callees'],walk),(2,['cli','index'],publish),(3,['cli','sync'],noop)]
        reducer.bind_walk_outputs(observation,actual)
        with self.assertRaises(ValueError):reducer.bind_walk_outputs(observation,actual[1:])
        with self.assertRaises(ValueError):reducer.bind_walk_outputs(observation,actual[:-1])

    def test_dependency_links_remain_inside_inventory(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);(root/'a').write_text('a');(root/'internal').symlink_to('a')
            sha=reducer.dependency_inventory(root);self.assertEqual(len(sha),64)
            (root/'a').write_text('b');self.assertNotEqual(reducer.dependency_inventory(root),sha)
            (root/'external').symlink_to(root.parent)
            with self.assertRaises(ValueError):reducer.dependency_inventory(root)

    def test_invalid_git_selector_never_runs(self):
        with self.assertRaises(ValueError):reducer.git_object(Path('.'),'--malformed')
        with self.assertRaises(ValueError):reducer.git_source_inventory(Path('.'),'--malformed')


@unittest.skipUnless(os.environ.get('SOURCE_TRUTH_V2_MANIFEST') and os.environ.get('SOURCE_TRUTH_V2_MANIFEST_SHA256'),
                     'requires explicitly supplied authenticated actual manifest')
class ActualReceiptTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        m=reducer.Manifest(Path(os.environ['SOURCE_TRUTH_V2_MANIFEST']),os.environ['SOURCE_TRUTH_V2_MANIFEST_SHA256'])
        cls.data,_=reducer.bound_inputs(m)
    def data_copy(self):return copy.deepcopy(self.data)
    def rejoin_legacy(self,d):
        d['legacy']=legacy_evaluate(d['inputs'],d['historical'],d['static'],d['cli'],d['digest'],d['semantic'],d['navigation'])
    def test_exact_actual_decision_preserves_legacy(self):
        data=self.data_copy();before=copy.deepcopy(data);result=reducer.v2.evaluate_v2(**data)
        self.assertEqual(data,before);self.assertEqual(result['legacy_decision'],data['legacy'])
        self.assertFalse(result['legacy_source_truth_pass']);self.assertFalse(result['raw_inclusion_pass'])
        self.assertTrue(result['source_qualified_v2_pass']);self.assertEqual(result['fixture_count'],81)
        self.assertEqual(result['new_raw_credit'],0);self.assertFalse(result['release_qualified'])
    def test_unknown_unaffected_raw_loss_never_waived(self):
        data=self.data_copy();row=next(x for x in data['inputs']['synthesis-all-static.json']['cases'] if x['suite']=='c-fnptr-synthesizer.test.ts')
        row['observed']['fn-pointer-dispatch']['found_in_rust']=1;self.rejoin_legacy(data)
        result=reducer.v2.evaluate_v2(**data);self.assertFalse(result['source_qualified_v2_pass'])
        self.assertTrue(any(x.get('rule')=='unmatched' for x in result['other_failures'] if isinstance(x,dict)))
    def test_changed_unaffected_source_control_never_waived(self):
        data=self.data_copy();row=next(x for x in data['semantic']['cases'] if x['id']!='spring-override')
        check=row['variants'][0]['checks'][0];check['graph']=not check['graph'];self.rejoin_legacy(data)
        result=reducer.v2.evaluate_v2(**data);self.assertFalse(result['source_qualified_v2_pass']);self.assertTrue(result['other_failures'])
    def test_wrong_legacy_and_typed_receipt_controls_rejected(self):
        for mutate in [lambda d:d['legacy']['other_failures'].clear(),
                       lambda d:d['interface']['snapshots']['literal']['audit']['tables']['direct_call_site'].append(['controlled','src','dst',2,36,1]),
                       lambda d:d['interface']['snapshots']['literal']['occurrences'][0]['metadata'].update(runtimeVerified=True),
                       lambda d:d['event']['snapshots']['literal']['event_tagged'].clear(),
                       lambda d:d['event']['missing_pairs'].clear(),lambda d:d.update(compiler_body=b'{}'),
                       lambda d:d['interface']['subject'].update(binary_sha256='0'*64)]:
            data=self.data_copy();mutate(data)
            with self.assertRaises((ValueError,AssertionError)):reducer.v2.evaluate_v2(**data)
    def test_changed_raw_identity_not_reclassified(self):
        data=self.data_copy();event=next(x for x in data['inputs']['synthesis-all-static.json']['cases'] if x['suite']=='spring-event-synthesizer.test.ts')
        event['observed']['spring-event']['one_missing']=[['other.java','method','call',1,1],'calls',['other.java','method','other',2,2]]
        self.rejoin_legacy(data)
        with self.assertRaises(ValueError):reducer.v2.evaluate_v2(**data)

if __name__=='__main__':unittest.main()
