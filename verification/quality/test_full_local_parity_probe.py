"""Synthetic custody controls, not measured original body outcomes."""
import copy,json,os,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
import library_probe as L
import extraction_shards as S
import fresh_runtime_matrix as F

class LibraryProbeCustody(unittest.TestCase):
    def test_exact_library_transfer_and_rejected_substitutions(self):
        Q=L.Q;commit=Q.git(Q.ROOT,'rev-parse','HEAD').decode()
        stamp=dict(repository='zanedonovan/codeweave',commit=commit,upstream=Q.PIN,run_id='99',run_attempt='1')
        member={'member_sha256':'5'*64,'archive':'synthetic-not-release'}
        with tempfile.TemporaryDirectory() as work, patch.dict(os.environ,{'GITHUB_REPOSITORY':stamp['repository'],'GITHUB_SHA':commit,'GITHUB_RUN_ID':'99','GITHUB_RUN_ATTEMPT':'1','RUNNER_TEMP':work}), patch.object(Q,'clean_revision'):
            base=Path(work).resolve();out=base/'evidence';out.mkdir();probe=base/'body-build/release/examples/portable_body_probe';probe.parent.mkdir(parents=True);probe.write_bytes(b'synthetic library example')
            log=base/'body-cargo.jsonl';artifact={'reason':'compiler-artifact','target':{'name':'portable_body_probe','kind':['example'],'src_path':str(Q.ROOT/'crates/extract/examples/portable_body_probe.rs')},'profile':{'opt_level':'3'},'executable':str(probe),'package_id':'synthetic package','features':[]}
            raw=(json.dumps(artifact)+'\n'+json.dumps({'reason':'build-finished','success':True})+'\n').encode();log.write_bytes(raw)
            prov=dict(candidate_commit=commit,candidate_source_objects={p:Q.git(Q.ROOT,'rev-parse',commit+':'+p).decode() for p in L.PATHS},cli_sha256=member['member_sha256'],release_member=member,probe_sha256=Q.digest(probe),cargo_artifacts_sha256=Q.sha(raw),probe_package_id=artifact['package_id'],probe_features=[],cargo_lock_sha256=Q.digest(Q.ROOT/'Cargo.lock'),probe_source_sha256=Q.digest(Q.ROOT/'crates/extract/examples/portable_body_probe.rs'))
            os.link(probe,base/'cargo-link')
            (out/'provenance.json').write_text(json.dumps(prov));(out/'candidate-run.json').write_text(json.dumps(stamp));L.stage(out,prov,probe,log)
            copied,receipt=L.bind(out,member,stamp);self.assertEqual(copied.read_bytes(),probe.read_bytes());self.assertEqual(receipt['scope'],L.SCOPE);self.assertNotIn('member_sha256',receipt)
            error=out/'library-probe-error.json';error.write_text('{}')
            with self.assertRaises(ValueError):L.bind(out,member,stamp)
            error.unlink()
            os.link(copied,base/'consumer-hard')
            with self.assertRaises(ValueError):L.bind(out,member,stamp)
            (base/'consumer-hard').unlink()
            for path in (out/L.PROBE,out/L.LOG,out/L.RECEIPT,out/'candidate-run.json',out/'provenance.json'):
                old=path.read_bytes();path.write_bytes(old+b'changed')
                with self.subTest(path=path.name),self.assertRaises((ValueError,TypeError,KeyError,OSError)):L.bind(out,member,stamp)
                path.write_bytes(old)
            with self.assertRaises(ValueError):L.bind(out,dict(member,member_sha256='0'*64),stamp)
            with self.assertRaises(ValueError):L.bind(out,member,dict(stamp,run_attempt='2'))
            wrong=copy.deepcopy(receipt);wrong['scope']='linux-reference-qa-only';(out/L.RECEIPT).write_text(json.dumps(wrong))
            with self.assertRaises(ValueError):L.bind(out,member,stamp)
            (out/L.RECEIPT).write_text(json.dumps(receipt)[:-1]+',"scope":"candidate-library-probe"}')
            with self.assertRaises(ValueError):L.bind(out,member,stamp)
            for fault in ('duplicate','wrong-kind','wrong-path','debug','no-final'):
                a=copy.deepcopy(artifact);rows=[a,{'reason':'build-finished','success':True}]
                if fault=='duplicate':rows.insert(0,a)
                elif fault=='wrong-kind':a['target']['kind']=['bin']
                elif fault=='wrong-path':a['target']['src_path']=str(Q.ROOT/'crates/cli/src/main.rs')
                elif fault=='debug':a['profile']['opt_level']='0'
                else:rows.pop()
                altered=('\n'.join(map(json.dumps,rows))+'\n').encode()
                with self.subTest(fault=fault),self.assertRaises(ValueError):L.check_cargo(altered,dict(prov,cargo_artifacts_sha256=Q.sha(altered)),str(Q.ROOT),str(probe))
            alias=base/'alias';alias.symlink_to(probe)
            with self.assertRaises(ValueError):L.copy_held(alias,base/'copy',L.PROBE_LIMIT,prov['probe_sha256'])
            with self.assertRaises(ValueError):L.copy_held(probe,base/'copy',L.PROBE_LIMIT,prov['probe_sha256'])
            with self.assertRaises(ValueError):L.copy_producer_probe(alias,base/'copy',prov['probe_sha256'])
    def test_literal_shards_distinct_and_total(self):
        profiles=S.profiles()
        legacy={k:v for k,v in profiles.items() if k!=S.OBJECT_NAME}
        self.assertEqual([x['count'] for x in legacy.values()],[82,50,60,62])
        self.assertEqual(len({l for p in legacy.values() for l in p['sites']['extraction']}),254)
        self.assertEqual(set(profiles),{k for k in F.PROFILES if F.is_extraction(k)})
        self.assertTrue(all(x['sources']['extraction']==S.SOURCE and x['subject']=='library-probe' for x in legacy.values()))
        object_profile=profiles['extract-object-literal-methods']
        self.assertEqual(object_profile['sources'],{'object-literal-methods':'3d4ac04efe47e58a16cfef2f667a820bebac98aa78652c7365a2fc38fe1fb83b'})
        self.assertEqual(object_profile['sites'],{'object-literal-methods':[40,75,94,110,120]})
        self.assertEqual((object_profile['count'],object_profile['declarations'],object_profile['subject']),(5,5,'library-probe'))
        keys={(f,n) for p in profiles.values() for f,lines in p['sites'].items() for n in lines}
        self.assertEqual(len(keys),259)
        new_keys={('object-literal-methods',n) for n in (40,75,94,110,120)}
        for k,p in F.PROFILES.items():
            if k not in profiles:
                self.assertFalse(new_keys & {(f,n) for f,lines in p.get('sites',{}).items() for n in lines})
        with patch.object(S,'OBJECT_LINES',(40,75,94,110,140)),self.assertRaises(ValueError):S.profiles()
        wrong=dict(S.SHARDS);wrong['extract-cpp-more']=(wrong['extract-imports'][0],wrong['extract-cpp-more'][1])
        with patch.object(S,'SHARDS',wrong),self.assertRaises(ValueError):S.profiles()
    def test_native_source_fallback_inventory(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);up=root/'up';up.mkdir();(up/'src').mkdir();native=root/'native';native.mkdir();reference=root/'reference';reference.mkdir()
            (reference/'src').symlink_to(up/'src');self.assertEqual(F.source_inventory('reference',reference,up),{'reference_source_link':str(up/'src')})
            self.assertEqual(F.source_inventory('native',native,up),{'native_source_absent':True})
            (native/'src').symlink_to(up/'src')
            with self.assertRaises(ValueError):F.source_inventory('native',native,up)
            (native/'src').unlink();(native/'src').mkdir()
            with self.assertRaises(ValueError):F.source_inventory('native',native,up)
