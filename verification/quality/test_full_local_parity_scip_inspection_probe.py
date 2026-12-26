"""Synthetic custody and registry controls; no original-body credit."""
import json,os,shutil,subprocess,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
import library_probe as L
import scip_inspection_probe as R
import scip_inspection_profiles as S
import fresh_runtime_matrix as F
import full_local_parity as P

class ScipInspectionCustody(unittest.TestCase):
    def test_exact_cargo_transfer_and_substitution(self):
        Q=L.Q;commit=Q.git(Q.ROOT,'rev-parse','HEAD').decode()
        stamp=dict(repository='zanedonovan/codeweave',commit=commit,upstream=Q.PIN,run_id='99',run_attempt='1')
        member={'member_sha256':'5'*64,'archive':'synthetic-not-release'}
        base={'candidate_commit':commit,'release_member':member,'cli_sha256':'5'*64,'probe_sha256':'6'*64,'rustc':'synthetic toolchain'}
        with tempfile.TemporaryDirectory() as work, patch.dict(os.environ,{'GITHUB_REPOSITORY':stamp['repository'],'GITHUB_SHA':commit,'GITHUB_RUN_ID':'99','GITHUB_RUN_ATTEMPT':'1','RUNNER_TEMP':work}), patch.object(Q,'clean_revision'), patch.object(R,'compiler_identity',return_value='synthetic toolchain'):
            root=Path(work).resolve();out=root/'evidence';out.mkdir()
            probe,log=R.paths();probe.parent.mkdir(parents=True);probe.write_bytes(b'synthetic SCIP example')
            artifact={'reason':'compiler-artifact','target':{'name':R.EXAMPLE,'kind':['example'],'crate_types':['bin'],'src_path':str(Q.ROOT/R.SOURCE)},'profile':{'opt_level':'3','test':False},'executable':str(probe),'package_id':'path+'+(Q.ROOT/'crates/indexer').as_uri()+'#cg-indexer@0.1.0','features':[],'manifest_path':str(Q.ROOT/'crates/indexer/Cargo.toml')}
            good=[artifact,{'reason':'build-finished','success':True}]
            encode=lambda rows:('\n'.join(map(json.dumps,rows))+'\n').encode()
            log.write_bytes(encode(good))
            (root/'scip-inspection-rustc.txt').write_text('synthetic toolchain\n')
            (root/'scip-inspection-build-rc').write_bytes(b'0\n')
            (out/'provenance.json').write_text(json.dumps(base))
            (out/'candidate-run.json').write_text(json.dumps(stamp))
            first=R.capture(probe,log,base)
            R.stage(out,base,probe,log,first)
            copied,receipt=R.bind(out,member,stamp)
            self.assertEqual(copied.read_bytes(),probe.read_bytes())
            self.assertEqual(receipt['scope'],R.SCOPE)
            self.assertIn('crates/indexer',receipt['candidate_source_objects'])
            self.assertNotEqual(receipt['probe_sha256'],base['probe_sha256'])
            for name in ('route-probe','core-query-probe','graph-navigation-probe','import-catalog-probe'):
                same=out/name;same.write_bytes(copied.read_bytes())
                with self.subTest(role=name),self.assertRaises(ValueError):R.bind(out,member,stamp)
                same.unlink()
            with self.assertRaises(ValueError):R.bind(out,member,dict(stamp,run_attempt='2'))
            with self.assertRaises(ValueError):R.bind(out,dict(member,member_sha256='0'*64),stamp)
            bad=out/R.ERROR;bad.write_text('{}')
            with self.assertRaises(ValueError):R.bind(out,member,stamp)
            bad.unlink()
            with self.assertRaises(ValueError):L.producer_digest(probe)
            os.link(copied,root/'consumer-hard')
            with self.assertRaises(ValueError):R.bind(out,member,stamp)
            (root/'consumer-hard').unlink()
            for item in (out/R.PROBE,out/R.LOG,out/R.RUSTC,out/R.RC,out/R.RECEIPT,out/'provenance.json',out/'candidate-run.json'):
                old=item.read_bytes();item.write_bytes(old+b'changed')
                with self.subTest(name=item.name),self.assertRaises((ValueError,TypeError,KeyError,OSError)):R.bind(out,member,stamp)
                item.write_bytes(old)
            for fault in ('duplicate','wrong-kind','wrong-path','debug','no-final','failed-final','wrong-exe','wrong-subject','wrong-feature','wrong-manifest','wrong-package','test-profile','wrong-crate-types'):
                a=json.loads(json.dumps(artifact));rows=[a,{'reason':'build-finished','success':True}]
                if fault=='duplicate':rows.insert(0,a)
                elif fault=='wrong-kind':a['target']['kind']=['bin']
                elif fault=='wrong-path':a['target']['src_path']=str(Q.ROOT/'crates/indexer/examples/inspect_routes.rs')
                elif fault=='debug':a['profile']['opt_level']='0'
                elif fault=='no-final':rows.pop()
                elif fault=='failed-final':rows[-1]['success']=False
                elif fault=='wrong-exe':a['executable']=str(root/'wrong')
                elif fault=='wrong-subject':a['target']['name']='inspect_routes'
                elif fault=='wrong-feature':a['features']=['syntax-hints']
                elif fault=='wrong-manifest':a['manifest_path']=str(Q.ROOT/'crates/core/Cargo.toml')
                elif fault=='wrong-package':a['package_id']='path+'+(Q.ROOT/'crates/core').as_uri()+'#cg-core@0.1.0'
                elif fault=='test-profile':a['profile']['test']=True
                elif fault=='wrong-crate-types':a['target']['crate_types']=['lib']
                log.write_bytes(encode(rows))
                with self.subTest(fault=fault),self.assertRaises(ValueError):R.capture(probe,log,base)
            log.write_bytes(encode(good))
            self.assertEqual(R.capture(probe,log,base),first)
    def test_profile_disjoint_scope_and_subject_count(self):
        profiles=S.profiles()
        keys={(f,n) for v in profiles.values() for f,ls in v['sites'].items() for n in ls}
        self.assertEqual(keys,{('scip-adapter',n) for n in (154,160,165,170,176,188,195,218)}|{('symbol-parser',n) for n in (13,28,36,41,48,55)})
        self.assertEqual(len(keys),14)
        all_other={(f,n) for name,v in F.PROFILES.items() if name not in profiles for f,ls in v.get('sites',{}).items() for n in ls}
        self.assertFalse(keys&all_other)
        member={'member_sha256':'5'*64};stamp={'run_attempt':'1'}
        receipt={'scope':R.SCOPE,'probe_sha256':'6'*64,'archive_member':member,'stamp':stamp}
        binding={'member':member,'scip_probe_receipt':receipt}
        for name in profiles:
            self.assertTrue(F.is_scip_inspection(name));self.assertFalse(F.is_probe(name));self.assertFalse(F.is_navigation_mixed(name));self.assertFalse(F.is_graph(name))
            self.assertEqual(F.binding_hash(name,binding),'5'*64)
            self.assertEqual(F.scip_hash(binding,stamp),'6'*64)
            for bad in (dict(receipt,scope=L.SCOPE),dict(receipt,probe_sha256='5'*64),dict(receipt,archive_member={}),dict(receipt,stamp={})):
                with self.assertRaises(ValueError):F.scip_hash({'member':member,'scip_probe_receipt':bad},stamp)
        with self.assertRaises(ValueError):F.binding_hash('receiver',binding)
        self.assertEqual(profiles['scip-wire-inspection']['aliases'],('../src/extraction/grammars','../src/extraction/scip-adapter','../src'))
        site=('__tests__/scip-adapter.test.ts',154)
        counts=P.report({site:dict(bucket='local-primary',source_sha256=profiles['scip-wire-inspection']['sources']['scip-adapter'],title='fixture')},{site:dict(profile='scip-wire-inspection-runtime-archive-scip-probe',native_raw='failed',reference='passed')})['subject_counts']
        self.assertEqual(counts[S.ROLE],{'paired':1,'raw_green':0,'raw_red':1})
        self.assertEqual(counts['packaged-cli']['paired'],0)
    def test_source_pin_refuses_before_static_node(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);d=root/'__tests__';d.mkdir();(d/'scip-adapter.test.ts').write_text('unreviewed')
            with self.assertRaises(ValueError):F.scip_inspection_audit('scip-wire-inspection',root,Path('/nonexistent/node'))
    def test_collector_rejects_foreign_optional_argument(self):
        with self.assertRaises(ValueError):F.collect(None,None,{}, {}, {}, {},scip_exe=Path('/wrong'))
        with self.assertRaises(ValueError):F.collect_scip_inspection(None,None,{}, {}, {}, {})
        with self.assertRaises(ValueError):F.collect(None,None,{}, {}, {}, {},scip_inspection=True,mixed=True,scip_exe=Path('/wrong'))
    def test_optional_stage_does_not_replace_mandatory_result(self):
        import stage_scip_inspection_probe as G
        with tempfile.TemporaryDirectory() as work, patch.dict(os.environ,{'RUNNER_TEMP':work}):
            root=Path(work).resolve();out=root/'body-evidence';out.mkdir()
            raw=out/'raw.json';decision=out/'decision.json';raw.write_bytes(b'raw original');decision.write_bytes(b'decision original')
            (out/'provenance.json').write_text('{}')
            (out/R.RECEIPT).write_text('partial receipt')
            with patch.object(R,'capture',side_effect=ValueError('synthetic optional missing')):
                with self.assertRaisesRegex(ValueError,'synthetic optional missing'):G.stage(out)
            self.assertEqual(raw.read_bytes(),b'raw original');self.assertEqual(decision.read_bytes(),b'decision original')
            self.assertFalse((out/R.RECEIPT).exists());self.assertTrue((out/R.ERROR).is_file())
