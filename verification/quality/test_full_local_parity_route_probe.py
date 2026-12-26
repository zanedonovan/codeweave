import json,os,shutil,subprocess,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
import library_probe as L
import route_probe as R
import route_shards as S
import extraction_shards as E
import synthesis_archive_profiles as SA
import context_archive_profiles as CA
import graph_navigation_profiles as GP
import checkout_archive_profiles as XP
import fresh_runtime_matrix as F
class RouteProbeCustody(unittest.TestCase):
    def test_exact_route_transfer_and_wrong_substitutions(self):
        Q=L.Q;commit=Q.git(Q.ROOT,'rev-parse','HEAD').decode()
        stamp=dict(repository='zanedonovan/codeweave',commit=commit,upstream=Q.PIN,run_id='99',run_attempt='1')
        member={'member_sha256':'5'*64,'archive':'synthetic-not-release'}
        base={'candidate_commit':commit,'release_member':member,'cli_sha256':'5'*64,'probe_sha256':'6'*64,'rustc':'synthetic toolchain'}
        with tempfile.TemporaryDirectory() as work, patch.dict(os.environ,{'GITHUB_REPOSITORY':stamp['repository'],'GITHUB_SHA':commit,'GITHUB_RUN_ID':'99','GITHUB_RUN_ATTEMPT':'1','RUNNER_TEMP':work}), patch.object(Q,'clean_revision'), patch.object(R,'compiler_identity',return_value='synthetic toolchain'):
            root=Path(work).resolve();out=root/'evidence';out.mkdir()
            probe,log=R.paths();probe.parent.mkdir(parents=True);probe.write_bytes(b'synthetic route example')
            artifact={'reason':'compiler-artifact','target':{'name':R.EXAMPLE,'kind':['example'],'src_path':str(Q.ROOT/R.SOURCE)},'profile':{'opt_level':'3'},'executable':str(probe),'package_id':'synthetic indexer','features':[]}
            good=[artifact,{'reason':'build-finished','success':True}]
            encode=lambda rows:('\n'.join(map(json.dumps,rows))+'\n').encode()
            log.write_bytes(encode(good))
            (root/'route-rustc.txt').write_text('synthetic toolchain\n')
            (root/'route-build-rc').write_bytes(b'0\n')
            (out/'provenance.json').write_text(json.dumps(base))
            (out/'candidate-run.json').write_text(json.dumps(stamp))
            os.link(probe,root/'cargo-hardlink')
            first=R.capture(probe,log,base)
            R.stage(out,base,probe,log,first)
            copied,receipt=R.bind(out,member,stamp)
            self.assertEqual(copied.read_bytes(),probe.read_bytes())
            self.assertEqual(receipt['scope'],R.SCOPE)
            self.assertIn('crates/indexer',receipt['candidate_source_objects'])
            self.assertNotEqual(receipt['probe_sha256'],base['probe_sha256'])
            with self.assertRaises((ValueError,TypeError,KeyError,OSError)):L.bind(out,member,stamp)
            with self.assertRaises(ValueError):R.bind(out,member,dict(stamp,run_attempt='2'))
            with self.assertRaises(ValueError):R.bind(out,dict(member,member_sha256='0'*64),stamp)
            bad=out/R.ERROR;bad.write_text('{}')
            with self.assertRaises(ValueError):R.bind(out,member,stamp)
            bad.unlink()
            alias=root/'producer-alias';alias.symlink_to(probe)
            with self.assertRaises(ValueError):R.capture(alias,log,base)
            with self.assertRaises(ValueError):L.producer_digest(probe) # portable default cannot accept route
            os.link(copied,root/'consumer-hard')
            with self.assertRaises(ValueError):R.bind(out,member,stamp)
            (root/'consumer-hard').unlink()
            for p in (out/R.PROBE,out/R.LOG,out/R.RUSTC,out/R.RC,out/R.RECEIPT,out/'provenance.json',out/'candidate-run.json'):
                old=p.read_bytes();p.write_bytes(old+b'changed')
                with self.subTest(path=p.name),self.assertRaises((ValueError,TypeError,KeyError,OSError)):R.bind(out,member,stamp)
                p.write_bytes(old)
            for fault in ('duplicate','wrong-kind','wrong-path','debug','no-final','failed-final','wrong-exe','wrong-subject'):
                a=json.loads(json.dumps(artifact));rows=[a,{'reason':'build-finished','success':True}]
                if fault=='duplicate':rows.insert(0,a)
                elif fault=='wrong-kind':a['target']['kind']=['bin']
                elif fault=='wrong-path':a['target']['src_path']=str(Q.ROOT/'crates/extract/examples/portable_body_probe.rs')
                elif fault=='debug':a['profile']['opt_level']='0'
                elif fault=='no-final':rows.pop()
                elif fault=='failed-final':rows[-1]['success']=False
                elif fault=='wrong-exe':a['executable']=str(root/'wrong')
                elif fault=='wrong-subject':a['target']['name']='portable_body_probe'
                log.write_bytes(encode(rows))
                with self.subTest(fault=fault),self.assertRaises(ValueError):R.capture(probe,log,base)
            log.write_bytes(encode(good))
            with self.assertRaises(ValueError):R.capture(probe,log,dict(base,probe_sha256=first['probe_sha256']))
            (root/'route-build-rc').write_bytes(b'7\n')
            with self.assertRaises(ValueError):R.capture(probe,log,base)
            (root/'route-build-rc').write_bytes(b'0\n')
            self.assertEqual(R.capture(probe,log,base),first)
    def test_exact_profiles_and_distinct_subject(self):
        p=S.profiles()
        self.assertEqual([v['count'] for v in p.values()],[31,30,29,25,3,4,3,3])
        keys={(f,n) for v in p.values() for f,ls in v['sites'].items() for n in ls}
        self.assertEqual(len(keys),128)
        self.assertFalse(keys & {(f,n) for v in E.profiles().values() for f,ls in v['sites'].items() for n in ls})
        added={(f,n) for name,v in p.items() if name in ('native-fabric-syntax','native-expo-syntax','bounded-framework-identities') for f,ls in v['sites'].items() for n in ls}
        self.assertEqual(added,{('fabric-view',n) for n in (17,42,48)}|{('expo-modules',n) for n in (17,53,66,76)}|{('bounded-framework-ids',n) for n in (25,37,45)})
        self.assertFalse(added & {(f,n) for name,v in F.PROFILES.items() if name not in p for f,ls in v.get('sites',{}).items() for n in ls})
        nest='routes-nest-source-detection'
        self.assertEqual(p[nest]['sites'],{'frameworks':[445,456,468]})
        self.assertEqual(p[nest]['manifest'],'25afafd9f088528c6a9936745ab328e58223a0840f1d4e2f10fa2a8a434c83ba')
        self.assertFalse({('frameworks',n) for n in (445,456,468)} & {(f,n) for name,v in F.PROFILES.items() if name!=nest for f,ls in v.get('sites',{}).items() for n in ls})
        self.assertEqual(p['native-fabric-syntax']['aliases'],('../src/resolution/frameworks/fabric','../src'))
        self.assertEqual(p['native-expo-syntax']['aliases'],('../src/resolution/frameworks/expo-modules','../src'))
        for name in p:
            self.assertTrue(F.is_route(name));self.assertTrue(F.is_probe(name));self.assertFalse(F.is_extraction(name))
            self.assertEqual(F.binding_key(name),'subject')
            self.assertEqual(F.binding_hash(name,{'scope':R.SCOPE,'probe_sha256':'5'*64}),'5'*64)
            with self.assertRaises(ValueError):F.binding_hash(name,{'scope':L.SCOPE,'probe_sha256':'5'*64})
            with self.assertRaises(ValueError):F.binding_hash(name,{'scope':R.SCOPE,'probe_sha256':'5'*64,'member_sha256':'6'*64})
        with self.assertRaises(ValueError):F.binding_hash('extract-imports',{'scope':R.SCOPE,'probe_sha256':'5'*64})
        bad=dict(S.SHARDS);bad['routes-rest-go-rust']=bad['routes-python-js']
        with patch.object(S,'SHARDS',bad),self.assertRaises(ValueError):S.profiles()
    def test_source_pin_rejects_before_node_execution(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);d=root/'__tests__';d.mkdir();(d/'frameworks.test.ts').write_text('unreviewed')
            with self.assertRaises(ValueError):F.route_audit('routes-python-js',root,Path('/nonexistent/node'))
            for name in ('native-fabric-syntax','native-expo-syntax','bounded-framework-identities','routes-nest-source-detection'):
                file,=S.profiles()[name]['sources'];(d/(file+'.test.ts')).write_text('unreviewed')
                with self.subTest(name=name),self.assertRaises(ValueError):F.route_audit(name,root,Path('/nonexistent/node'))
    def test_independent_route_rejection_keeps_prior_rows(self):
        prior={('old',1):{'native_raw':'passed'}}
        checkpoint=[]
        def run_rejected(profile,*args):
            self.assertTrue(F.is_route(profile))
            raise ValueError('synthetic route rejected')
        with patch.object(F,'measure',side_effect=run_rejected),patch.object(F,'validate',side_effect=ValueError('unqualified')):
            observed,bundles=F.collect_route(None,None,{}, {}, {}, prior,checkpoint=lambda o,b:checkpoint.append((dict(o),tuple(b))))
        self.assertEqual(observed,prior)
        self.assertEqual(set(bundles),set(S.profiles()))
        self.assertEqual(len(checkpoint),8)
        self.assertTrue(all(o==prior for o,_ in checkpoint))
        self.assertTrue(all(x['status']=='rejected' and 'qualification_error' in x for x in bundles.values()))

    def test_native_source_fallback_inventory(self):
        with tempfile.TemporaryDirectory() as work:
            p=Path(work);up=p/'up';up.mkdir();(up/'src').mkdir();native=p/'native';native.mkdir()
            self.assertEqual(F.source_inventory('native',native,up),{'native_source_absent':True})
            (native/'src').symlink_to(up/'src')
            with self.assertRaises(ValueError):F.source_inventory('native',native,up)
            (native/'src').unlink();(native/'src').mkdir()
            with self.assertRaises(ValueError):F.source_inventory('native',native,up)
    def test_failed_roles_do_not_erase_earlier_pairs(self):
        prior={('already-paired',1):{'native_raw':'passed'}}
        for role,collect,selected in (
            ('archive',F.collect,{k for k in F.PROFILES if not F.is_probe(k) and not F.is_scip_inspection(k)}-set(SA.profiles())-set(CA.profiles())-set(GP.profiles())-set(XP.profiles())-{k for k in F.PROFILES if F.is_public_mcp(k)}),
            ('extraction',F.collect_probe,{k for k in F.PROFILES if F.is_extraction(k)}),
            ('route',F.collect_route,{k for k in F.PROFILES if F.is_route(k)}),
            ('public-mcp',F.collect_public_mcp,{k for k in F.PROFILES if F.is_public_mcp(k)})):
            first=next(k for k in F.PROFILES if k in selected)
            accepted={('synthetic-'+role,2):{'native_raw':'passed'}}
            checkpoints=[]
            def measure(profile,*args):
                self.assertIn(profile,selected)
                if profile!=first:raise ValueError('synthetic independent rejection')
                return {'profile':profile,'status':'complete'}
            def validate(bundle,**kwargs):
                if bundle['status']!='complete':raise ValueError('synthetic unqualified')
                return accepted,{}
            with patch.object(F,'measure',side_effect=measure) as measured,patch.object(F,'validate',side_effect=validate):
                observed,bundles=collect(None,None,{}, {}, {}, prior,checkpoint=lambda o,b:checkpoints.append((dict(o),tuple(b))))
            self.assertEqual(observed,prior|accepted)
            self.assertEqual(set(bundles),selected)
            self.assertEqual([call.args[0] for call in measured.call_args_list],[k for k in F.PROFILES if k in selected])
            self.assertEqual(len(checkpoints),len(selected))
            self.assertTrue(all(o==prior|accepted for o,_ in checkpoints))
            self.assertTrue(all(b['status']=='rejected' and 'qualification_error' in b for k,b in bundles.items() if k!=first))
            prior=observed

    def test_adapter_refuses_missing_and_unbridged_native_subject(self):
        node=shutil.which("node")
        self.assertIsNotNone(node)
        self.assertEqual(subprocess.check_output([node,"--version"],text=True).strip(),"v24.24.0")
        with tempfile.TemporaryDirectory() as work:
            root=Path(work)
            shutil.copyfile(F.HERE/"route_adapter.mjs",root/"route_adapter.mjs")
            shutil.copyfile(F.HERE/"test_route_adapter.mjs",root/"test_route_adapter.mjs")
            cp=subprocess.run([node,root/"test_route_adapter.mjs"],cwd=root,env={**os.environ,"TMPDIR":work},capture_output=True,timeout=30)
            self.assertEqual(cp.returncode,0,cp.stderr.decode(errors="replace"))

    def test_optional_workflow_failure_does_not_abort_mandatory_step(self):
        workflow=(L.Q.ROOT/'.github/workflows/release-candidates.yml').read_text()
        start=workflow.index('          # Optional independent source-local route probe;')
        end=workflow.index('      - name: Require 335 paired original bodies',start)
        script=workflow[start:end]
        for mode,expected in [('compiler',7),('example',9),('marker',None)]:
            with self.subTest(mode=mode),tempfile.TemporaryDirectory() as work:
                root=Path(work)
                if mode=='marker':(root/'route-build-rc').mkdir()
                fake='rustc() { return 7; }' if mode=='compiler' else 'rustc() { printf synthetic; }'
                fake+='\ntimeout() { return 9; }'
                cp=subprocess.run(['bash','-c','set -euo pipefail\n'+fake+'\n'+script+'\nprintf mandatory-reached'],env={**os.environ,'RUNNER_TEMP':work},capture_output=True,timeout=10)
                self.assertEqual(cp.returncode,0,cp.stderr.decode())
                self.assertEqual(cp.stdout,b'mandatory-reached')
                if expected is not None:self.assertEqual((root/'route-build-rc').read_text(),str(expected)+'\n')

    def test_optional_staging_error_keeps_mandatory_decision(self):
        import run_whole_bodies as W
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);mandatory=root/'decision.json';mandatory.write_text('mandatory raw result')
            (root/R.RECEIPT).write_text('partial route receipt')
            (root/R.ERROR).mkdir() # sidecar deliberately unwritable, decision must survive.
            W.record_route_error(root,ValueError('optional failure'))
            self.assertEqual(mandatory.read_text(),'mandatory raw result')
            self.assertFalse((root/R.RECEIPT).exists())
