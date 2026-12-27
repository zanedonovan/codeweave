"""Synthetic checkout custody and facade controls, never original-body evidence."""
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import fresh_runtime_matrix as F
import checkout_archive_profiles as XP
import checkout_archive_lane as XL
class CheckoutArchive(unittest.TestCase):
    def test_exact_profiles_and_distinct_default_exclusions(self):
        for name,count,source,lines in ((XP.SCOPE_NAME,17,XP.SCOPE_SOURCE,XP.SCOPE_LINES),(XP.SYNC_NAME,12,XP.SYNC_SOURCE,XP.SYNC_LINES)):
            p=XP.profiles()[name];file,=p['sources']
            self.assertEqual(p['sources'][file],source);self.assertEqual(p['sites'][file],lines)
            self.assertEqual(p['count'],count);self.assertTrue(F.is_checkout(name))
            self.assertFalse(F.is_graph(name) or F.is_probe(name) or F.is_context(name) or F.is_navigation_mixed(name))
            self.assertTrue(F.needs_source_audit(name));self.assertEqual(F.binding_key(name),'member')
            self.assertEqual(F.binding_hash(name,{'member_sha256':'5'*64}),'5'*64)
            for other,spec in F.PROFILES.items():
                if other!=name:self.assertFalse(set((file,l) for l in lines)&{(f,l) for f,ll in spec.get('sites',{}).items() for l in ll})
    def test_hook_assertions_do_not_count_as_body_calls(self):
        expected=[dict(file='sync.test.ts',line=588,title='setup only',expect_sites=3),
                  dict(file='sync.test.ts',line=603,title='all',expect_sites=3),
                  dict(file='sync.test.ts',line=481,title='ordinary',expect_sites=2)]
        observations={(r['file'],r['title']):{'status':'passed'} for r in expected}
        good=b'{"title":"setup only","calls":1}\n{"title":"all","calls":4}\n{"title":"ordinary","calls":2}\n'
        r=XL.augment(observations,good,expected)
        self.assertEqual(r['sync.test.ts','setup only']['observed_assertion_calls'],1)
        self.assertEqual(r['sync.test.ts','setup only']['observed_body_assertion_calls'],0)
        self.assertFalse(r['sync.test.ts','setup only']['asserted'])
        self.assertEqual(r['sync.test.ts','all']['observed_body_assertion_calls'],3)
        self.assertEqual(r['sync.test.ts','ordinary']['observed_body_assertion_calls'],2)
        for bad in (good.replace(b'"calls":4',b'"calls":5'),good.replace(b'"calls":2',b'"calls":3'),good+good.splitlines()[0]+b'\n'):
            with self.assertRaises(ValueError):XL.augment(observations,bad,expected)
    def test_owned_checkout_lane_isolated_git_and_no_native_source_fallback(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);up=root/'upstream';up.mkdir();(up/'src').mkdir();(up/'node_modules').mkdir()
            (up/'src'/'never-read').write_text('upstream fixture')
            (up/'package.json').write_text('{}');(up/'dist').mkdir()
            for profile,spec in XP.profiles().items():
                file,=spec['sources']
                for native in (False,True):
                    base=root/(profile+str(native));base.mkdir()
                    expected=[dict(file=file+'.test.ts',title='Synthetic case',line=1,expect_sites=1)]
                    def refused(argv,**kwargs):
                        lane=kwargs['cwd'];env=kwargs['env']
                        self.assertEqual(F.source_inventory(lane.name,lane,up),
                            {'native_source_absent':True} if native else {'reference_source_link':str(up/'src')})
                        self.assertEqual(env['GIT_ALLOW_PROTOCOL'],'file')
                        self.assertEqual(env['GIT_TERMINAL_PROMPT'],'0')
                        self.assertEqual(env['GIT_CONFIG_NOSYSTEM'],'1')
                        self.assertEqual(Path(env['GIT_CONFIG_GLOBAL']).read_bytes(),XL.git_config(profile in (XP.SCOPE_NAME,XP.WORKTREE_NAME)))
                        self.assertEqual(env['CHECKOUT_ASSERTIONS'],str(lane/XP.COUNT_NAME))
                        cfg=json.loads((lane/'vitest.config.mjs').read_text().removeprefix('export default '))
                        self.assertEqual(cfg['resolve']['alias'],[{'find':a,'replacement':str(lane/'adapter.mjs')} for a in spec['aliases']] if native else [])
                        self.assertEqual(env.get('P238_PROFILE'),spec.get('publication_role'))
                        if spec.get('requires_reference_build'):
                            self.assertEqual((lane/'package.json').read_bytes(),(up/'package.json').read_bytes())
                            if native:
                                self.assertEqual((lane/'dist/bin/codegraph.js').read_bytes(),(F.V/spec['launcher']).read_bytes())
                            else:self.assertEqual((lane/'dist').resolve(),up/'dist')
                        if native:
                            for target,source in spec['copies'].items():self.assertEqual((lane/target).read_bytes(),(F.V/source).read_bytes())
                        return subprocess.CompletedProcess(argv,1,b'',b'synthetic refusal')
                    with self.assertRaisesRegex(RuntimeError,'reporter missing'):
                        XL.lane(base,up,root/'synthetic-exe',native,{file:b'// synthetic'},pattern='^unexecuted$',expected=expected,profile=profile,vitest_runner=refused)
            with self.assertRaisesRegex(ValueError,'authenticated owned'):
                XL.lane(root,up,root/'synthetic-exe',True,{'sync':b''},pattern='^x$',expected=[],profile=XP.SYNC_NAME)
    def test_directory_facade_no_fallback_and_truncated_file_roster_refusal(self):
        node=shutil.which('node');self.assertIsNotNone(node)
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);private=root/'private';private.mkdir()
            for target,source in XP.profiles()[XP.SCOPE_NAME]['copies'].items():shutil.copyfile(F.V/source,root/target)
            driver=root/'synthetic.mjs'
            driver.write_text('''
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import * as facade from './adapter.mjs';
import {fileRoster,fixtureRoot,pathValue,invoke,transport} from './checkout-cli.mjs';
let privateDir=process.env.TMPDIR;
const child=path.join(privateDir,'child');fs.mkdirSync(child);
assert.equal(fixtureRoot(child),child);
assert.throws(()=>fixtureRoot(path.dirname(privateDir)),/foreign fixture root/);
assert.throws(()=>pathValue('../outside'),/invalid relative fixture path/);
assert.equal(fileRoster({repo:'r',truncated:false,files:[{path:'src/x.ts'}]}).files.length,1);
for(const r of [{repo:'r',truncated:true,files:[]},{repo:'x',truncated:false,files:[]},
 {repo:'r',truncated:false,files:[{path:'x'},{path:'x'}]}])
 assert.throws(()=>fileRoster(r),/BROKEN_CHECKOUT_TRANSPORT/);
facade.initGrammars();facade.loadAllGrammars();
for(const name of ['extractFromSource','detectLanguage','getSupportedLanguages','normalizePath','blankCudaConstructs'])
 assert.throws(()=>facade[name](),/UNSUPPORTED_CHECKOUT_DIRECTORY_EXPORT/);
assert.throws(()=>facade.CodeGraph.initSync(child),/UNSUPPORTED_CHECKOUT_DIRECTORY_EXPORT/);
assert.throws(()=>facade.scanDirectory(path.join(privateDir,'missing')),/^Error: BROKEN_CHECKOUT_TRANSPORT/);
assert.throws(()=>transport(()=>{throw Error('CHECKOUT_CLI_NONZERO: exit 7: synthetic')}),/^Error: CHECKOUT_CLI_NONZERO/);
process.env.CODEWEAVE_BODY_BINARY=process.execPath;
assert.throws(()=>invoke(['-e','process.exit(7)']),/^Error: CHECKOUT_CLI_NONZERO: exit 7:/);
process.env.CODEWEAVE_BODY_BINARY=path.join(privateDir,'missing-executable');
assert.throws(()=>invoke([]),/^Error: BROKEN_CHECKOUT_TRANSPORT/);
''')
            run=subprocess.run([node,driver],cwd=root,env={'TMPDIR':str(private),'PATH':str(Path(node).parent)+':/usr/bin:/bin'},capture_output=True,timeout=30)
            self.assertEqual(run.returncode,0,run.stderr.decode())
    def test_both_pinned_source_refuse_before_node(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);d=root/'__tests__';d.mkdir()
            for profile,spec in XP.profiles().items():
                file,=spec['sources'];target=d/(file+'.test.ts');target.parent.mkdir(parents=True,exist_ok=True);target.write_text('unreviewed')
                with self.assertRaises(ValueError):F.checkout_audit(profile,root,Path('/nonexistent/node'))
    def test_publication_profile_identity_and_nested_reporter(self):
        for role,file,source,lines,manifest,audit,aliases,scope in XP.PUBLICATION_PROFILES:
            name='publication-'+role;p=XP.profiles()[name]
            self.assertTrue(F.is_checkout_sync(name))
            self.assertEqual(p['sources'],{file:source});self.assertEqual(p['sites'],{file:lines})
            self.assertEqual(p['manifest'],manifest);self.assertEqual(p['publication_audit'],audit)
            self.assertEqual(p['exact_nested_paths'],role=='pipeline')
            self.assertEqual(bool(p.get('requires_reference_build')),role=='status')
            for other,spec in F.PROFILES.items():
                if other!=name:self.assertFalse(set((file,l) for l in lines)&{(f,l) for f,ll in spec.get('sites',{}).items() for l in ll})
        root=Path('/private/native/__tests__');files=('integration/full-pipeline',)
        exact=str(root/'integration/full-pipeline.test.ts')
        self.assertEqual(XL.base.suite_file({'name':exact},files,root),'integration/full-pipeline.test.ts')
        for foreign in ('full-pipeline.test.ts',str(root/'full-pipeline.test.ts'),exact.replace('/native/','/reference/'),exact.replace('/integration/','/other/')):
            with self.assertRaises(ValueError):XL.base.suite_file({'name':foreign},files,root)
        with self.assertRaises(ValueError):XL.base.suite_file({'name':exact},('../full-pipeline',),root)
        frames=[f'AssertionError: test\n    at callback ({exact}:193:20)']
        self.assertEqual(F.first_original_frame(frames,nested=True),dict(path=exact,file='integration/full-pipeline.test.ts',line=193,column=20))
        self.assertIsNone(F.first_original_frame(frames))
        foreign=str(root/'foreign.test.ts')
        self.assertEqual(F.first_original_frame([f'AssertionError: test\n    at callback ({foreign}:1:2)\n    at callback ({exact}:193:20)'],nested=True)['path'],foreign)
