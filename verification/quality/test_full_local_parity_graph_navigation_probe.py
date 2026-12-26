import json,os,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
import library_probe as L
import graph_navigation_probe as R
class GraphNavigationProbeCustody(unittest.TestCase):
    def test_exact_graph_navigation_transfer_and_wrong_substitutions(self):
        Q=L.Q;commit=Q.git(Q.ROOT,'rev-parse','HEAD').decode()
        stamp=dict(repository='zanedonovan/codeweave',commit=commit,upstream=Q.PIN,run_id='99',run_attempt='1')
        member={'member_sha256':'5'*64,'archive':'synthetic-not-release'}
        base={'candidate_commit':commit,'release_member':member,'cli_sha256':'5'*64,'probe_sha256':'6'*64,'rustc':'synthetic toolchain'}
        with tempfile.TemporaryDirectory() as work, patch.dict(os.environ,{'GITHUB_REPOSITORY':stamp['repository'],'GITHUB_SHA':commit,'GITHUB_RUN_ID':'99','GITHUB_RUN_ATTEMPT':'1','RUNNER_TEMP':work}), patch.object(Q,'clean_revision'), patch.object(R,'compiler_identity',return_value='synthetic toolchain'):
            root=Path(work).resolve();out=root/'evidence';out.mkdir()
            probe,log=R.paths();probe.parent.mkdir(parents=True);probe.write_bytes(b'synthetic graph-navigation example')
            artifact={'reason':'compiler-artifact','target':{'name':R.EXAMPLE,'kind':['example'],'crate_types':['bin'],'src_path':str(Q.ROOT/R.SOURCE)},'profile':{'opt_level':'3','test':False},'executable':str(probe),'package_id':'path+'+(Q.ROOT/'crates/core').as_uri()+'#cg-core@0.1.0','features':['verification-probes'],'manifest_path':str(Q.ROOT/'crates/core/Cargo.toml')}
            good=[artifact,{'reason':'build-finished','success':True}]
            encode=lambda rows:('\n'.join(map(json.dumps,rows))+'\n').encode()
            log.write_bytes(encode(good))
            (root/'graph-navigation-rustc.txt').write_text('synthetic toolchain\n')
            (root/'graph-navigation-build-rc').write_bytes(b'0\n')
            (out/'provenance.json').write_text(json.dumps(base))
            (out/'candidate-run.json').write_text(json.dumps(stamp))
            os.link(probe,root/'cargo-hardlink')
            first=R.capture(probe,log,base)
            R.stage(out,base,probe,log,first)
            copied,receipt=R.bind(out,member,stamp)
            self.assertEqual(copied.read_bytes(),probe.read_bytes())
            self.assertEqual(receipt['scope'],R.SCOPE)
            self.assertIn('crates/core',receipt['candidate_source_objects'])
            self.assertNotEqual(receipt['probe_sha256'],base['probe_sha256'])
            same_route=out/'route-probe';same_route.write_bytes(copied.read_bytes())
            with self.assertRaises(ValueError):R.bind(out,member,stamp)
            same_route.unlink()
            same_core=out/'core-query-probe';same_core.write_bytes(copied.read_bytes())
            with self.assertRaises(ValueError):R.bind(out,member,stamp)
            same_core.unlink()
            for other in ('inspect_routes','core_query_probe'):
                producer=probe.with_name(other);producer.write_bytes(probe.read_bytes())
                with self.assertRaises(ValueError):R.capture(probe,log,base)
                producer.unlink()
            with self.assertRaises((ValueError,TypeError,KeyError,OSError)):L.bind(out,member,stamp)
            with self.assertRaises(ValueError):R.bind(out,member,dict(stamp,run_attempt='2'))
            with self.assertRaises(ValueError):R.bind(out,dict(member,member_sha256='0'*64),stamp)
            bad=out/R.ERROR;bad.write_text('{}')
            with self.assertRaises(ValueError):R.bind(out,member,stamp)
            bad.unlink()
            alias=root/'producer-alias';alias.symlink_to(probe)
            with self.assertRaises(ValueError):R.capture(alias,log,base)
            with self.assertRaises(ValueError):L.producer_digest(probe) # portable default cannot accept graph-navigation
            os.link(copied,root/'consumer-hard')
            with self.assertRaises(ValueError):R.bind(out,member,stamp)
            (root/'consumer-hard').unlink()
            for p in (out/R.PROBE,out/R.LOG,out/R.RUSTC,out/R.RC,out/R.RECEIPT,out/'provenance.json',out/'candidate-run.json'):
                old=p.read_bytes();p.write_bytes(old+b'changed')
                with self.subTest(path=p.name),self.assertRaises((ValueError,TypeError,KeyError,OSError)):R.bind(out,member,stamp)
                p.write_bytes(old)
            for fault in ('duplicate','wrong-kind','wrong-path','debug','no-final','failed-final','wrong-exe','wrong-subject','wrong-feature','wrong-manifest','wrong-package','test-profile','wrong-crate-types'):
                a=json.loads(json.dumps(artifact));rows=[a,{'reason':'build-finished','success':True}]
                if fault=='duplicate':rows.insert(0,a)
                elif fault=='wrong-kind':a['target']['kind']=['bin']
                elif fault=='wrong-path':a['target']['src_path']=str(Q.ROOT/'crates/extract/examples/portable_body_probe.rs')
                elif fault=='debug':a['profile']['opt_level']='0'
                elif fault=='no-final':rows.pop()
                elif fault=='failed-final':rows[-1]['success']=False
                elif fault=='wrong-exe':a['executable']=str(root/'wrong')
                elif fault=='wrong-subject':a['target']['name']='portable_body_probe'
                elif fault=='wrong-feature':a['features']=['syntax-hints']
                elif fault=='wrong-manifest':a['manifest_path']=str(Q.ROOT/'crates/indexer/Cargo.toml')
                elif fault=='wrong-package':a['package_id']='path+'+(Q.ROOT/'crates/indexer').as_uri()+'#cg-indexer@0.1.0'
                elif fault=='test-profile':a['profile']['test']=True
                elif fault=='wrong-crate-types':a['target']['crate_types']=['lib']
                log.write_bytes(encode(rows))
                with self.subTest(fault=fault),self.assertRaises(ValueError):R.capture(probe,log,base)
            log.write_bytes(encode(good))
            with self.assertRaises(ValueError):R.capture(probe,log,dict(base,probe_sha256=first['probe_sha256']))
            (root/'graph-navigation-build-rc').write_bytes(b'7\n')
            with self.assertRaises(ValueError):R.capture(probe,log,base)
            (root/'graph-navigation-build-rc').write_bytes(b'0\n')
            self.assertEqual(R.capture(probe,log,base),first)
