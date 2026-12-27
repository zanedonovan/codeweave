import json,os,shutil,subprocess,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
import library_probe as L
import core_query_probe as R
import core_query_shards as S
import extraction_shards as E
import synthesis_archive_profiles as SA
import context_archive_profiles as CA
import graph_navigation_profiles as GP
import checkout_archive_profiles as XP
import fresh_runtime_matrix as F
class CoreProbeCustody(unittest.TestCase):
    def test_exact_core_transfer_and_wrong_substitutions(self):
        Q=L.Q;commit=Q.git(Q.ROOT,'rev-parse','HEAD').decode()
        stamp=dict(repository='zanedonovan/codeweave',commit=commit,upstream=Q.PIN,run_id='99',run_attempt='1')
        member={'member_sha256':'5'*64,'archive':'synthetic-not-release'}
        base={'candidate_commit':commit,'release_member':member,'cli_sha256':'5'*64,'probe_sha256':'6'*64,'rustc':'synthetic toolchain'}
        with tempfile.TemporaryDirectory() as work, patch.dict(os.environ,{'GITHUB_REPOSITORY':stamp['repository'],'GITHUB_SHA':commit,'GITHUB_RUN_ID':'99','GITHUB_RUN_ATTEMPT':'1','RUNNER_TEMP':work}), patch.object(Q,'clean_revision'), patch.object(R,'compiler_identity',return_value='synthetic toolchain'):
            root=Path(work).resolve();out=root/'evidence';out.mkdir()
            probe,log=R.paths();probe.parent.mkdir(parents=True);probe.write_bytes(b'synthetic core example')
            artifact={'reason':'compiler-artifact','target':{'name':R.EXAMPLE,'kind':['example'],'crate_types':['bin'],'src_path':str(Q.ROOT/R.SOURCE)},'profile':{'opt_level':'3','test':False},'executable':str(probe),'package_id':'path+'+(Q.ROOT/'crates/core').as_uri()+'#cg-core@0.1.0','features':['syntax-hints'],'manifest_path':str(Q.ROOT/'crates/core/Cargo.toml')}
            good=[artifact,{'reason':'build-finished','success':True}]
            encode=lambda rows:('\n'.join(map(json.dumps,rows))+'\n').encode()
            log.write_bytes(encode(good))
            (root/'core-rustc.txt').write_text('synthetic toolchain\n')
            (root/'core-build-rc').write_bytes(b'0\n')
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
            with self.assertRaises((ValueError,TypeError,KeyError,OSError)):L.bind(out,member,stamp)
            with self.assertRaises(ValueError):R.bind(out,member,dict(stamp,run_attempt='2'))
            with self.assertRaises(ValueError):R.bind(out,dict(member,member_sha256='0'*64),stamp)
            bad=out/R.ERROR;bad.write_text('{}')
            with self.assertRaises(ValueError):R.bind(out,member,stamp)
            bad.unlink()
            alias=root/'producer-alias';alias.symlink_to(probe)
            with self.assertRaises(ValueError):R.capture(alias,log,base)
            with self.assertRaises(ValueError):L.producer_digest(probe) # portable default cannot accept core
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
                elif fault=='wrong-feature':a['features']=[]
                elif fault=='wrong-manifest':a['manifest_path']=str(Q.ROOT/'crates/indexer/Cargo.toml')
                elif fault=='wrong-package':a['package_id']='path+'+(Q.ROOT/'crates/indexer').as_uri()+'#cg-indexer@0.1.0'
                elif fault=='test-profile':a['profile']['test']=True
                elif fault=='wrong-crate-types':a['target']['crate_types']=['lib']
                log.write_bytes(encode(rows))
                with self.subTest(fault=fault),self.assertRaises(ValueError):R.capture(probe,log,base)
            log.write_bytes(encode(good))
            with self.assertRaises(ValueError):R.capture(probe,log,dict(base,probe_sha256=first['probe_sha256']))
            (root/'core-build-rc').write_bytes(b'7\n')
            with self.assertRaises(ValueError):R.capture(probe,log,base)
            (root/'core-build-rc').write_bytes(b'0\n')
            self.assertEqual(R.capture(probe,log,base),first)
    def test_exact_profiles_and_distinct_subject(self):
        p=S.profiles()
        self.assertEqual([v['count'] for v in p.values()],[23,16,9,11,3,22,6,4,5])
        keys={(f,n) for v in p.values() for f,ls in v['sites'].items() for n in ls}
        self.assertEqual(len(keys),99)
        import route_shards,source_utility_shards
        for other in (E.profiles(),route_shards.profiles(),source_utility_shards.profiles()):
            self.assertFalse(keys & {(f,n) for v in other.values() for f,ls in v['sites'].items() for n in ls})
        for name in p:
            self.assertTrue(F.is_core(name));self.assertTrue(F.is_probe(name));self.assertFalse(F.is_extraction(name))
            self.assertEqual(F.binding_key(name),'subject')
            self.assertEqual(F.binding_hash(name,{'scope':R.SCOPE,'probe_sha256':'5'*64}),'5'*64)
            with self.assertRaises(ValueError):F.binding_hash(name,{'scope':L.SCOPE,'probe_sha256':'5'*64})
            with self.assertRaises(ValueError):F.binding_hash(name,{'scope':'candidate-route-probe','probe_sha256':'5'*64})
            with self.assertRaises(ValueError):F.binding_hash(name,{'scope':R.SCOPE,'probe_sha256':'5'*64,'member_sha256':'6'*64})
        with self.assertRaises(ValueError):F.binding_hash('extract-imports',{'scope':R.SCOPE,'probe_sha256':'5'*64})
        bad=dict(S.SHARDS);bad['query-grammar']=bad['identifier-words']
        with patch.object(S,'SHARDS',bad),self.assertRaises(ValueError):S.profiles()
    def test_source_pin_rejects_before_node_execution(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);d=root/'__tests__';d.mkdir();(d/'identifier-segments.test.ts').write_text('unreviewed')
            with self.assertRaises(ValueError):F.core_audit('identifier-words',root,Path('/nonexistent/node'))
    def test_independent_core_rejection_keeps_prior_rows(self):
        prior={('old',1):{'native_raw':'passed'}}
        checkpoint=[]
        def run_rejected(profile,*args):
            self.assertTrue(F.is_core(profile))
            raise ValueError('synthetic core rejected')
        with patch.object(F,'measure',side_effect=run_rejected),patch.object(F,'validate',side_effect=ValueError('unqualified')):
            observed,bundles=F.collect_core(None,None,{}, {}, {}, prior,checkpoint=lambda o,b:checkpoint.append((dict(o),tuple(b))))
        self.assertEqual(observed,prior)
        self.assertEqual(set(bundles),set(S.profiles()))
        self.assertEqual(len(checkpoint),9)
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
            ('core',F.collect_core,{k for k in F.PROFILES if F.is_core(k)}),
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
            shutil.copyfile(F.HERE/"core_query_adapter.mjs",root/"adapter.mjs")
            script=r"""
import assert from 'node:assert/strict';
import * as a from './adapter.mjs';
for (const invoke of [
  () => new a.default(), () => a.default.initSync(),
  () => new a.ToolHandler(), () => a.deriveProjectNameTokens(),
  () => a.getExploreOutputBudget(), () => a.getExploreBudget(),
  () => a.scorePathRelevance('path','query',[]),
  () => a.planFrontload('/tmp','x'), () => a.findIndexedSubprojectRoots('/tmp'),
  () => a.suggestSymbols({},'x'), () => a.searchSymbol({},'x'),
  () => a.getFileForViewer({},'x','q'), () => a.buildSymbolGraph({}),
  () => a.expandCallers({}), () => a.popularSymbolHint({})
]) assert.throws(invoke,/BROKEN_PORTABLE_ADAPTER_TRANSPORT: unselected core query source API/);
assert.deepEqual(a.PAGE_SIZE,{forbidden:true});
assert.ok(Object.isFrozen(a.PAGE_SIZE));
for (const invoke of [
  () => a.parseQuery('x'), () => a.boundedEditDistance('a','b',2),
  () => a.normalizeQuerySpelling('x'), () => a.splitIdentifierSegments('x'),
  () => a.extractProseCandidates('x'), () => a.normalizeProseWord('x'),
  () => a.segmentLookupVariants('x'), () => a.isDistinctiveIdentifier('x'),
  () => a.scorePathRelevance('x','y',new Set(['z'])),
  () => a.scanDynamicDispatch('x','go',1),
  () => a.hasStructuralKeyword('x'), () => a.extractCodeTokens('x'),
  () => a.isStructuralPrompt('x'), () => a.findMatchLines(['x'],'x'),
  () => a.buildSnippetBlocks(['x'],[0]), () => a.isGeneratedFile('src/a.pb.go'),
  () => a.isTestFile('src/foo.test.ts')
]) assert.throws(invoke,/BROKEN_PORTABLE_ADAPTER_TRANSPORT: native core query failed/);
for (const classify of [a.isGeneratedFile,a.isTestFile])
  for (const invalid of ['', '../x.ts', '/x.ts', 'src//x.ts', 'src/./x.ts', 'src/x y.ts', 'src/x\\y.ts', 'é.ts', 'x'.repeat(4097), 1])
    assert.throws(()=>classify(invalid),/BROKEN_PORTABLE_ADAPTER_TRANSPORT: unselected core query source API/);
"""
            (root/"adapter-check.mjs").write_text(script)
            cp=subprocess.run([node,root/"adapter-check.mjs"],cwd=root,env={**os.environ,"TMPDIR":work,"CODEWEAVE_BODY_BINARY":str(root/"absent-probe")},capture_output=True,timeout=30)
            self.assertEqual(cp.returncode,0,cp.stderr.decode(errors="replace"))

    def test_prompt_shard_audit_admits_only_imported_literal_calls_and_token_result_sort(self):
        # Hosted full-local-parity installs this exact upstream dependency.
        # Standalone unit runs can supply the same installed reference explicitly.
        up=Path(os.environ.get('CODEWEAVE_REFERENCE_ROOT',str(L.Q.ROOT/'.full-reference')))
        if not (up/'node_modules/typescript/package.json').is_file():
            self.skipTest('pinned original TypeScript dependency not available')
        node=Path(shutil.which('node'))
        profile='prompt-intent-shapes'
        selected=F.selector_rows(profile,up,node)
        audited=F.core_audit(profile,up,node)
        self.assertEqual(len(selected),22)
        self.assertEqual(sum(r['expect_sites'] for r in selected),112)
        self.assertEqual([r['line'] for r in audited['rows']],S.profiles()[profile]['sites']['frontload-hook'])
        self.assertTrue(all(c['name'] in {'isStructuralPrompt','hasStructuralKeyword','extractCodeTokens'} and c['arity']==1
                            for r in audited['rows'] for c in r['calls']))
        header=(
            "import { describe, it, expect, beforeEach, afterEach } from 'vitest';\n"
            "import * as fs from 'fs';\n"
            "import * as os from 'os';\n"
            "import * as path from 'path';\n"
            "import { planFrontload, findIndexedSubprojectRoots, isStructuralPrompt, hasStructuralKeyword, extractCodeTokens } from '../src/directory';\n"
        )
        def audit(body,imports=header):
            source=imports+"it('fixture',()=>{"+body+"});\n"
            return subprocess.run([node,F.HERE/'core_query_audit.cjs',up],input=json.dumps({
                'file':'frontload-hook.test.ts','source':source,'lines':[6]}).encode(),
                capture_output=True,timeout=30)
        good=audit("expect(extractCodeTokens('x').sort()).toEqual([]);expect(hasStructuralKeyword('x')).toBe(false);")
        self.assertEqual(good.returncode,0,good.stderr.decode(errors='replace'))
        self.assertEqual([c['name'] for c in json.loads(good.stdout)['rows'][0]['calls']],
                         ['extractCodeTokens','hasStructuralKeyword'])
        for body in (
            "expect(extractCodeTokens('x').sort((a,b)=>0)).toEqual([]);",
            "expect(hasStructuralKeyword('x').sort()).toEqual([]);",
            "expect(['x'].sort()).toEqual([]);expect(hasStructuralKeyword('x')).toBe(false);",
            "expect(extractCodeTokens('x','y')).toEqual([]);",
            "expect(extractCodeTokens('x'+'y')).toEqual([]);",
            "const extractCodeTokens=x=>[];expect(extractCodeTokens('x').sort()).toEqual([]);",
            "const hasStructuralKeyword=x=>true;expect(hasStructuralKeyword('x')).toBe(true);",
            "expect(planFrontload('x','y')).toEqual([]);expect(hasStructuralKeyword('x')).toBe(false);",
            "expect(findIndexedSubprojectRoots('x')).toEqual([]);expect(hasStructuralKeyword('x')).toBe(false);",
            "expect(fs.readFileSync('x')).toEqual([]);expect(hasStructuralKeyword('x')).toBe(false);",
        ):
            with self.subTest(body=body):
                refused=audit(body)
                self.assertNotEqual(refused.returncode,0)
                self.assertIn(b'Error:',refused.stderr)
        alias=audit("expect(tokens('x')).toEqual([]);",
                    header.replace('extractCodeTokens }','extractCodeTokens as tokens }'))
        self.assertNotEqual(alias.returncode,0)
        self.assertIn(b'aliased core import',alias.stderr)

    def test_portal_shard_audit_pins_pure_helper_and_local_fixture_body(self):
        up=Path(os.environ.get('CODEWEAVE_REFERENCE_ROOT',str(L.Q.ROOT/'.full-reference')))
        if not (up/'node_modules/typescript/package.json').is_file():
            self.skipTest('pinned original TypeScript dependency not available')
        node=Path(shutil.which('node'))
        profile='portal-lexical-helpers'
        selected=F.selector_rows(profile,up,node)
        audited=F.core_audit(profile,up,node)
        self.assertEqual(len(selected),6)
        self.assertEqual(sum(r['expect_sites'] for r in selected),13)
        self.assertEqual([r['line'] for r in audited['rows']],[42,47,54,64,71,78])
        self.assertEqual([r['bounded_loop'] for r in audited['rows']],[False]*5+[True])
        self.assertEqual({r['numbered_helper'] for r in audited['rows']},
                         {'1365879311dceb93044786d778398d6e1128c396c401c5ce6b528881af0b4e37'})
        self.assertEqual([r['calls'][0]['name'] for r in audited['rows']],
                         ['findMatchLines']*2+['buildSnippetBlocks']*4)
        file='portal-code-search.test.ts'
        original=(up/'__tests__'/file).read_text()
        def audit(source,lines=(42,47,54,64,71,78)):
            return subprocess.run([node,F.HERE/'core_query_audit.cjs',up],input=json.dumps({
                'file':file,'source':source,'lines':lines}).encode(),capture_output=True,timeout=30)
        self.assertEqual(audit(original).returncode,0)
        # Keep line coordinates intact. Exact fixture body modifications,
        # type-only inventory changes and shadowed imported/helper bindings
        # cannot be accepted by the source-specific audit.
        for old,new in (
            ('Array.from({ length: n }, (_, i) => `line ${i + 1}`)','Array.from({ length: n }, (_, i) => `line ${i + 2}`)'),
            ("describe('buildSnippetBlocks', () => {","describe('buildSnippetBlocks', () => { const numbered = (n: number) => [];"),
            ("describe('findMatchLines', () => {","describe('findMatchLines', () => { const findMatchLines = () => [];"),
            ('i < blocks.length; i++','i <= blocks.length; i++'),
            ('[10, 40, 70, 100, 130, 160]','[40, 10, 70, 100, 130, 160]'),
            ('buildSnippetBlocks(lines, [19])','searchSymbol(lines, [19])'),
            ('type CodeSearchStore,','CodeSearchStore,'),
            ('  findMatchLines,','  findMatchLines as other,'),
            ('const lines = numbered(6);','const lines = [\'a\', \'b\'];'),
        ):
            self.assertEqual(original.count(old),1,old)
            with self.subTest(old=old):
                refused=audit(original.replace(old,new,1))
                self.assertNotEqual(refused.returncode,0)
                self.assertIn(b'Error:',refused.stderr)
        self.assertNotEqual(audit(original,[103]).returncode,0)

    def test_path_classifier_audit_requires_exact_pinned_literal_bodies(self):
        up=Path(os.environ.get('CODEWEAVE_REFERENCE_ROOT',str(L.Q.ROOT/'.full-reference')))
        if not (up/'node_modules/typescript/package.json').is_file():
            self.skipTest('pinned original TypeScript dependency not available')
        node=Path(shutil.which('node'))
        for profile,file,name,lines,counts,first,module in (
            ('generated-path-hints','generated-detection.test.ts','isGeneratedFile',[21,32,37,48],[6,2,8,5],
             'api/cosmos/bank/v1beta1/tx_grpc.pb.go','../src/extraction/generated-detection'),
            ('test-path-hints','is-test-file.test.ts','isTestFile',[24,31,36,47,56],[4,2,8,5,3],
             'okhttp/src/jvmTest/kotlin/okhttp3/CallTest.kt','../src/search/query-utils'),
        ):
            with self.subTest(profile=profile):
                selected=F.selector_rows(profile,up,node)
                audited=F.core_audit(profile,up,node)
                self.assertEqual([r['line'] for r in audited['rows']],lines)
                self.assertEqual([len(r['calls']) for r in audited['rows']],counts)
                self.assertEqual(sum(r['expect_sites'] for r in selected),sum(counts))
                self.assertTrue(all(c['name']==name and c['arity']==1
                                    for r in audited['rows'] for c in r['calls']))
                original=(up/'__tests__'/file).read_text()
                def audit(source,selection=lines):
                    return subprocess.run([node,F.HERE/'core_query_audit.cjs',up],input=json.dumps({
                        'file':file,'source':source,'lines':selection}).encode(),capture_output=True,timeout=30)
                self.assertEqual(audit(original).returncode,0)
                for old,new in (
                    (module,'../src/wrong-module'),
                    ("'"+first+"'","'../escape.ts'"),
                    ("'"+first+"'","path"),
                    ("'"+first+"'","'x'.repeat(4097)"),
                    (name+"('"+first+"')","Boolean("+name+"('"+first+"'))"),
                    (".toBe(true)",".toEqual(true)"),
                    (".toBe(true)",".toBe(Boolean(true))"),
                    (".toBe(true);",".toBe(true); void 0;"),
                    ("describe('"+name+"', () => {","describe('"+name+"', () => { const other = true;"),
                ):
                    self.assertIn(old,original)
                    refused=audit(original.replace(old,new,1))
                    self.assertNotEqual(refused.returncode,0,(old,new))
                    self.assertIn(b'Error:',refused.stderr)
                self.assertNotEqual(audit(original,lines[:-1]).returncode,0)
                with tempfile.TemporaryDirectory() as work:
                    fake=Path(work);d=fake/'__tests__';d.mkdir()
                    (d/file).write_text(original.replace(first,'different.ts',1))
                    with self.assertRaises(ValueError):
                        F.core_audit(profile,fake,Path('/nonexistent/node'))

    def test_actual_portable_shim_core_aliases_have_no_source_fallback(self):
        # Exercise the actual shim's setup; deliberately reject the transport,
        # not a fabricated Vitest result or a claimed body observation.
        import core_query_runner as runner
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);up=root/'upstream';up.mkdir();(up/'src').mkdir();(up/'node_modules').mkdir()
            (up/'src'/'never-read').write_text('reference source marker')
            for name,profile in S.profiles().items():
                base=root/name; base.mkdir()
                def rejected(argv,**kwargs):
                    native=base/'native'
                    self.assertEqual(kwargs['cwd'],native)
                    self.assertEqual(F.source_inventory('native',native,up),{'native_source_absent':True})
                    self.assertEqual((native/'adapter.mjs').read_bytes(),(F.HERE/'core_query_adapter.mjs').read_bytes())
                    config=json.loads((native/'vitest.config.mjs').read_text().removeprefix('export default '))
                    self.assertEqual(config['resolve']['alias'],[{'find':a,'replacement':str(native/'adapter.mjs')} for a in profile['aliases']])
                    self.assertEqual(config['test']['setupFiles'],['./assertions.mjs'])
                    self.assertEqual(kwargs['env']['CODEWEAVE_BODY_BINARY'],str(root/'absent-probe'))
                    return subprocess.CompletedProcess(argv,1,b'',b'deliberate missing native transport')
                with self.subTest(profile=name),self.assertRaisesRegex(RuntimeError,'deliberate missing native transport'):
                    runner.lane.lane(base,up,root/'absent-probe',True,{'fixture':b'// synthetic setup only'},pattern='^unexecuted$',expected_count=1,require_assertions=True,adapter_path=F.HERE/'core_query_adapter.mjs',alias_names=profile['aliases'],deny_source_fallback=True,vitest_runner=rejected)

    def test_core_collection_follows_existing_utility_checkpoint(self):
        import ast,full_local_parity as P
        main=next(n for n in ast.parse(Path(P.__file__).read_text()).body if isinstance(n,ast.FunctionDef) and n.name=='main')
        calls={}
        for n in ast.walk(main):
            if isinstance(n,ast.Call) and isinstance(n.func,ast.Attribute) and isinstance(n.func.value,ast.Name) and n.func.value.id=='fresh_runtime_matrix':
                calls[n.func.attr]=n.lineno
        self.assertLess(calls['collect_utility'],calls['collect_core'])

    def test_optional_workflow_failure_does_not_abort_mandatory_step(self):
        workflow=(L.Q.ROOT/'.github/workflows/release-candidates.yml').read_text()
        start=workflow.index('          # Optional independent source-only core query probe;')
        end=workflow.index('      - name: Require 335 paired original bodies',start)
        script=workflow[start:end]
        for mode,expected in [('compiler',7),('example',9),('marker',None)]:
            with self.subTest(mode=mode),tempfile.TemporaryDirectory() as work:
                root=Path(work)
                if mode=='marker':(root/'core-build-rc').mkdir()
                fake='rustc() { return 7; }' if mode=='compiler' else 'rustc() { printf synthetic; }'
                fake+='\ntimeout() { return 9; }'
                cp=subprocess.run(['bash','-c','set -euo pipefail\n'+fake+'\n'+script+'\nprintf mandatory-reached'],env={**os.environ,'RUNNER_TEMP':work},capture_output=True,timeout=10)
                self.assertEqual(cp.returncode,0,cp.stderr.decode())
                self.assertEqual(cp.stdout,b'mandatory-reached')
                if expected is not None:self.assertEqual((root/'core-build-rc').read_text(),str(expected)+'\n')

    def test_optional_staging_error_keeps_mandatory_decision(self):
        import run_whole_bodies as W
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);mandatory=root/'decision.json';mandatory.write_text('mandatory raw result')
            (root/R.RECEIPT).write_text('partial core receipt')
            (root/R.ERROR).mkdir() # sidecar deliberately unwritable, decision must survive.
            W.record_core_error(root,ValueError('optional failure'))
            self.assertEqual(mandatory.read_text(),'mandatory raw result')
            self.assertFalse((root/R.RECEIPT).exists())
