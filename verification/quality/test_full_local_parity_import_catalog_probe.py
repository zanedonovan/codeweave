"""Synthetic custody and registry controls; no original-body credit."""
import json,os,shutil,subprocess,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
import library_probe as L
import import_catalog_probe as R
import import_catalog_profiles as S
import fresh_runtime_matrix as F
import full_local_parity as P

class ImportCatalogCustody(unittest.TestCase):
    def test_exact_cargo_transfer_and_substitution(self):
        Q=L.Q;commit=Q.git(Q.ROOT,'rev-parse','HEAD').decode()
        stamp=dict(repository='zanedonovan/codeweave',commit=commit,upstream=Q.PIN,run_id='99',run_attempt='1')
        member={'member_sha256':'5'*64,'archive':'synthetic-not-release'}
        base={'candidate_commit':commit,'release_member':member,'cli_sha256':'5'*64,'probe_sha256':'6'*64,'rustc':'synthetic toolchain'}
        with tempfile.TemporaryDirectory() as work, patch.dict(os.environ,{'GITHUB_REPOSITORY':stamp['repository'],'GITHUB_SHA':commit,'GITHUB_RUN_ID':'99','GITHUB_RUN_ATTEMPT':'1','RUNNER_TEMP':work}), patch.object(Q,'clean_revision'), patch.object(R,'compiler_identity',return_value='synthetic toolchain'):
            root=Path(work).resolve();out=root/'evidence';out.mkdir()
            probe,log=R.paths();probe.parent.mkdir(parents=True);probe.write_bytes(b'synthetic import example')
            artifact={'reason':'compiler-artifact','target':{'name':R.EXAMPLE,'kind':['example'],'crate_types':['bin'],'src_path':str(Q.ROOT/R.SOURCE)},'profile':{'opt_level':'3','test':False},'executable':str(probe),'package_id':'path+'+(Q.ROOT/'crates/indexer').as_uri()+'#cg-indexer@0.1.0','features':[],'manifest_path':str(Q.ROOT/'crates/indexer/Cargo.toml')}
            good=[artifact,{'reason':'build-finished','success':True}]
            encode=lambda rows:('\n'.join(map(json.dumps,rows))+'\n').encode()
            log.write_bytes(encode(good))
            (root/'import-catalog-rustc.txt').write_text('synthetic toolchain\n')
            (root/'import-catalog-build-rc').write_bytes(b'0\n')
            (out/'provenance.json').write_text(json.dumps(base))
            (out/'candidate-run.json').write_text(json.dumps(stamp))
            first=R.capture(probe,log,base)
            R.stage(out,base,probe,log,first)
            copied,receipt=R.bind(out,member,stamp)
            self.assertEqual(copied.read_bytes(),probe.read_bytes())
            self.assertEqual(receipt['scope'],R.SCOPE)
            self.assertIn('crates/indexer',receipt['candidate_source_objects'])
            self.assertNotEqual(receipt['probe_sha256'],base['probe_sha256'])
            for name in ('route-probe','core-query-probe','graph-navigation-probe'):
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
        profile=S.profiles()[S.NAME];keys={(f,n) for f,v in profile['sites'].items() for n in v}
        self.assertEqual(len(keys),14)
        self.assertEqual(profile['sites']['resolution'],[534,556,578,597,645,653,660,667,677,690,695,701,707,721])
        all_other={(f,n) for name,v in F.PROFILES.items() if name!=S.NAME for f,ls in v.get('sites',{}).items() for n in ls}
        self.assertFalse(keys&all_other)
        self.assertTrue(F.is_import_catalog(S.NAME));self.assertTrue(F.is_probe(S.NAME));self.assertFalse(F.is_route(S.NAME))
        self.assertEqual(F.binding_hash(S.NAME,{'scope':R.SCOPE,'probe_sha256':'a'*64}),'a'*64)
        for scope in (L.SCOPE,'candidate-route-probe','candidate-core-query-probe'):
            with self.assertRaises(ValueError):F.binding_hash(S.NAME,{'scope':scope,'probe_sha256':'a'*64})
        site=('__tests__/resolution.test.ts',534)
        counts=P.report({site:dict(bucket='local-primary',source_sha256=S.SOURCE,title='fixture')},{site:dict(profile=S.NAME+'-runtime-import-catalog-probe',native_raw='failed',reference='passed')})['subject_counts']
        self.assertEqual(counts[R.SCOPE],{'paired':1,'raw_green':0,'raw_red':1})
        self.assertEqual(counts['packaged-cli']['paired'],0)
    def test_source_pin_refuses_before_static_node(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);d=root/'__tests__';d.mkdir();(d/'resolution.test.ts').write_text('unreviewed')
            with self.assertRaises(ValueError):F.import_catalog_audit(S.NAME,root,Path('/nonexistent/node'))
    def test_adapter_refuses_private_operations_and_absent_native(self):
        node=shutil.which('node');self.assertIsNotNone(node)
        self.assertEqual(subprocess.check_output([node,'--version'],text=True).strip(),'v24.24.0')
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);shutil.copyfile(F.HERE/'import_catalog_adapter.mjs',root/'adapter.mjs')
            script=r"""
import assert from 'node:assert/strict';
import * as a from './adapter.mjs';
for (const invoke of [
 ()=>a.createResolver(),()=>new a.CodeGraph(),()=>a.DatabaseConnection(),
 ()=>a.matchReference(),()=>a.loadCppIncludeDirs(),
 ()=>a.resolveImportPath('./x','src/a.ts','typescript',{getAllFiles:()=>['src/x.ts'],fileExists:()=>false})
]) assert.throws(invoke,/BROKEN_PORTABLE_ADAPTER_TRANSPORT: unselected import catalog source API/);
for (const invoke of [
 ()=>a.resolveImportPath('./x','src/a.ts','typescript',{getAllFiles:()=>['src/x.ts'],fileExists:()=>true}),
 ()=>a.extractImportMappings('src/a.ts',"import {x} from './x'",'typescript'),
 ()=>a.resolveJvmImport({language:'kotlin',referenceKind:'imports',referenceName:'example.X'},{getNodesByQualifiedName:()=>[]})
]) assert.throws(invoke,/BROKEN_PORTABLE_ADAPTER_TRANSPORT: actual import catalog failed/);
"""
            (root/'check.mjs').write_text(script)
            cp=subprocess.run([node,root/'check.mjs'],cwd=root,env={**os.environ,'CODEWEAVE_BODY_BINARY':str(root/'absent')},capture_output=True,timeout=30)
            self.assertEqual(cp.returncode,0,cp.stderr.decode(errors='replace'))
    def test_cpp_profile_scope_counts_and_manifest_refusal(self):
        profile=S.profiles()[S.CPP_NAME]
        self.assertEqual(profile['sites']['resolution'],[2871,2893,2916,2938,2961,3005,3029,3052])
        self.assertEqual(profile['manifest'],'e815f435cdb27dcf1acd6cb806afae9585e57215f8289a20d63c41797e8b7104')
        self.assertEqual(profile['count'],8)
        self.assertTrue(F.is_import_catalog(S.CPP_NAME))
        self.assertEqual(F.binding_hash(S.CPP_NAME,{'scope':R.SCOPE,'probe_sha256':'a'*64}),'a'*64)
        self.assertNotEqual(profile['copies'],S.profiles()[S.NAME]['copies'])
        keys={(f,n) for f,v in profile['sites'].items() for n in v}
        other={(f,n) for name,v in F.PROFILES.items() if name!=S.CPP_NAME for f,ls in v.get('sites',{}).items() for n in ls}
        self.assertFalse(keys&other)
        with self.assertRaises(ValueError):F.validate_manifest(S.CPP_NAME,[])
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);d=root/'__tests__';d.mkdir();(d/'resolution.test.ts').write_text('unreviewed')
            with self.assertRaises(ValueError):F.import_catalog_audit(S.CPP_NAME,root,Path('/nonexistent/node'))

    def test_cpp_adapter_uses_predicate_and_exact_native_request_without_discovery(self):
        node=shutil.which('node');self.assertIsNotNone(node)
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);shutil.copyfile(F.HERE/'cpp_import_catalog_adapter.mjs',root/'adapter.mjs')
            stub=root/'echo';stub.write_text('#!'+node+'\nprocess.stdin.on("data",b=>process.stdout.write(b));\n');stub.chmod(0o700)
            source=r"""
import assert from 'node:assert/strict';
import * as a from './adapter.mjs';
const ctx={getAllFiles:()=>['include/x.hpp','src/main.cpp'],getCppIncludeDirs:()=>['include'],fileExists:p=>p==='include/x.hpp'};
assert.deepEqual(a.resolveImportPath('x','src/main.cpp','cpp',ctx),
 {op:'cppSelect',file:'src/main.cpp',spelling:'x',language:'cpp',files:['include/x.hpp'],dirs:['include']});
assert.deepEqual(a.resolveImportPath('missing.h','main.c','c',{getAllFiles:()=>[],fileExists:()=>false}),
 {op:'cppSelect',file:'main.c',spelling:'missing.h',language:'c',files:[],dirs:[]});
assert.deepEqual(a.extractImportMappings('main.cpp','#include <x>','cpp'),
 {op:'cppMappings',file:'main.cpp',language:'cpp',source:'#include <x>'});
a.clearCppIncludeDirCache();
for(const f of [
 ()=>a.resolveImportPath('x','src/main.cpp','cpp',{...ctx,fileExists:()=>true}),
 ()=>a.resolveImportPath('x','src/main.cpp','cpp',{...ctx,fileExists:()=>false}),
 ()=>a.resolveImportPath('x','src/main.cpp','cpp',{...ctx,getAllFiles:()=>['include/x.hpp','include/x.hpp']}),
 ()=>a.resolveImportPath('../x','src/main.cpp','cpp',ctx),
 ()=>a.resolveImportPath('x','/src/main.cpp','cpp',ctx),
 ()=>a.resolveImportPath('x','src/main.cpp','cpp',{...ctx,getCppIncludeDirs:()=>['../include']}),
 ()=>a.resolveImportPath('x','src/main.cpp','cpp',{...ctx,getCppIncludeDirs:()=>Array.from({length:65},(_,i)=>'i'+i)}),
 ()=>a.resolveImportPath('x','src/main.cpp','cpp',{...ctx,getAllFiles:()=>Array.from({length:257},(_,i)=>'i'+i)}),
 ()=>a.resolveImportPath('x','src/main.cpp','cpp',{getAllFiles:()=>[],fileExists:()=>true}),
 ()=>a.extractImportMappings('main.cpp','x'.repeat(1024*1024+1),'cpp'),
 ()=>a.loadCppIncludeDirs(),()=>new a.CodeGraph(),()=>a.resolveJvmImport(),()=>a.clearCppIncludeDirCache('x')
]) assert.throws(f,/BROKEN_PORTABLE_ADAPTER_TRANSPORT: unselected C\/C\+\+ include catalog source API/);
"""
            (root/'check.mjs').write_text(source)
            cp=subprocess.run([node,root/'check.mjs'],cwd=root,env={**os.environ,'CODEWEAVE_BODY_BINARY':str(stub)},capture_output=True,timeout=30)
            self.assertEqual(cp.returncode,0,cp.stderr.decode(errors='replace'))

    def test_optional_stage_does_not_replace_mandatory_result(self):
        import stage_import_catalog_probe as G
        with tempfile.TemporaryDirectory() as work, patch.dict(os.environ,{'RUNNER_TEMP':work}):
            root=Path(work).resolve();out=root/'body-evidence';out.mkdir()
            raw=out/'raw.json';decision=out/'decision.json';raw.write_bytes(b'raw original');decision.write_bytes(b'decision original')
            (out/'provenance.json').write_text('{}')
            (out/R.RECEIPT).write_text('partial receipt')
            with patch.object(R,'capture',side_effect=ValueError('synthetic optional missing')):
                with self.assertRaisesRegex(ValueError,'synthetic optional missing'):G.stage(out)
            self.assertEqual(raw.read_bytes(),b'raw original');self.assertEqual(decision.read_bytes(),b'decision original')
            self.assertFalse((out/R.RECEIPT).exists());self.assertTrue((out/R.ERROR).is_file())
