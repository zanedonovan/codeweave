"""Synthetic custody/selector controls only, never original runtime evidence."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import context_archive_profiles as CP
import context_archive_lane as CL
import fresh_runtime_matrix as F

class ContextArchive(unittest.TestCase):
    def test_exact_context_role_registry_and_retained_not_default(self):
        p=CP.profiles()[CP.NAME]
        self.assertEqual(p['sources'],{'context':CP.SOURCE})
        self.assertEqual(p['sites']['context'],[168,182,189,205,214,224,238,251,264,278,290,303,318,329,348,354,365])
        self.assertEqual(p['count'],17)
        self.assertEqual(p['manifest'],'bc216e82ff89ed6ace6893a1d66c381a997f7e224e4b0b4229d20313916f24f7')
        self.assertTrue(F.is_context(CP.NAME))
        self.assertFalse(F.is_graph(CP.NAME) or F.is_probe(CP.NAME))
        self.assertTrue(F.needs_source_audit(CP.NAME))
        self.assertEqual(F.binding_key(CP.NAME),'member')
        self.assertEqual(F.binding_hash(CP.NAME,{'member_sha256':'5'*64}),'5'*64)
        with self.assertRaises((ValueError,KeyError)):F.binding_hash(CP.NAME,{'probe_sha256':'5'*64})
        expected={('context',l) for l in p['sites']['context']}
        for name,spec in F.PROFILES.items():
            if name!=CP.NAME:
                self.assertFalse(expected & {(f,l) for f,ls in spec.get('sites',{}).items() for l in ls})
        with tempfile.TemporaryDirectory() as work:
            for label in ('reference','native'):
                root=Path(work)/label
                self.assertEqual(CL.environment(root,'default')['CONTEXT_RETAIN'],'0')
                self.assertEqual(CL.environment(root,'retained')['CONTEXT_RETAIN'],'1' if label=='native' else '0')

    def test_context_count_bytes_exact_titles_zero_and_malformed_refusal(self):
        expected=[{'title':'A','expect_sites':2},{'title':'B','expect_sites':1}]
        good=b'{"title":"A","calls":2}\n{"title":"B","calls":0}\n'
        self.assertEqual(CL.counts(good,expected),{'A':2,'B':0})
        for bad in [
            b'',good.rstrip(b'\n'),good+good.splitlines()[0]+b'\n',
            good.replace(b'"B"',b'"unexpected"'),good.replace(b'"calls":2',b'"calls":3'),
            good.replace(b'"calls":2',b'"calls":true'),good.replace(b'"calls":2',b'"calls":-1'),
            good.replace(b'"calls":2',b'"calls":1,"calls":2'),good+b'{}\n',
        ]:
            with self.subTest(bad=bad),self.assertRaises(ValueError):CL.counts(bad,expected)
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);count=root/CP.COUNT_NAME;count.write_bytes(good)
            self.assertEqual(CL.read_counts(count),good)
            import os
            os.link(count,root/'another')
            with self.assertRaises(ValueError):CL.read_counts(count)
            (root/'another').unlink();(root/'alias').symlink_to(count)
            with self.assertRaises((ValueError,OSError)):CL.read_counts(root/'alias')

    def test_context_fixture_native_has_no_source_fallback_and_retention_is_explicit(self):
        expected=[{'file':'context.test.ts','title':'Synthetic selected','expect_sites':1}]
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);up=root/'upstream';up.mkdir();(up/'src').mkdir();(up/'node_modules').mkdir()
            (up/'src'/'never-read').write_text('reference fixture')
            for mode in ('default','retained'):
                for port in (False,True):
                    base=root/(mode+str(port));base.mkdir()
                    def refused(argv,**kwargs):
                        lane=kwargs['cwd'];env=kwargs['env']
                        self.assertEqual(F.source_inventory(lane.name,lane,up),
                            {'native_source_absent':True} if port else {'reference_source_link':str(up/'src')})
                        self.assertEqual(env['CONTEXT_ASSERTIONS'],str(lane/CP.COUNT_NAME))
                        self.assertEqual(env['CONTEXT_RETAIN'],'1' if port and mode=='retained' else '0')
                        self.assertFalse((lane/CP.COUNT_NAME).exists())
                        cfg=json.loads((lane/'vitest.config.mjs').read_text().removeprefix('export default '))
                        self.assertEqual(cfg['resolve']['alias'],[{'find':'../src/index','replacement':str(lane/'adapter.mjs')}] if port else [])
                        self.assertEqual(cfg['test']['setupFiles'],['./assertions.mjs'])
                        self.assertEqual((lane/'assertions.mjs').read_bytes(),CL.SETUP.read_bytes())
                        if port:self.assertEqual((lane/'adapter.mjs').read_bytes(),CL.ADAPTER.read_bytes())
                        return subprocess.CompletedProcess(argv,1,b'',b'synthetic refusal')
                    with self.subTest(mode=mode,port=port),self.assertRaisesRegex(RuntimeError,'context reporter missing'):
                        CL.lane(base,up,root/'synthetic-exe',port,{'context':b'// synthetic source'},pattern='^unexecuted$',expected=expected,mode=mode,vitest_runner=refused)
            with self.assertRaisesRegex(ValueError,'authenticated owned'):
                CL.lane(root,up,root/'synthetic-exe',True,{'context':b''},pattern='^x$',expected=expected)

    def test_context_single_profile_refusal_and_success_conserve_prior_checkpoint(self):
        prior={('already-paired',1):{'native_raw':'passed'}};extra={('synthetic-context',2):{'native_raw':'failed'}}
        for accepted in (False,True):
            checkpoints=[]
            def measure(profile,*args):
                self.assertEqual(profile,CP.NAME)
                if not accepted:raise ValueError('synthetic context refusal')
                return {'profile':profile,'status':'complete'}
            def validate(bundle,**kwargs):
                if not accepted:raise ValueError('synthetic unqualified')
                return extra,{}
            with patch.object(F,'measure',side_effect=measure) as measured,patch.object(F,'validate',side_effect=validate):
                observed,bundles=F.collect_context(None,None,{}, {}, {},prior,checkpoint=lambda o,b:checkpoints.append((dict(o),tuple(b))))
            self.assertEqual([x.args[0] for x in measured.call_args_list],[CP.NAME])
            want=prior|extra if accepted else prior
            self.assertEqual(observed,want)
            self.assertEqual(checkpoints,[(want,(CP.NAME,))])
            self.assertEqual('qualification_error' in bundles[CP.NAME],not accepted)

    def test_context_source_pin_refuses_before_node_execution(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);d=root/'__tests__';d.mkdir();(d/'context.test.ts').write_text('unreviewed')
            with self.assertRaises(ValueError):F.context_audit(CP.NAME,root,Path('/nonexistent/node'))
