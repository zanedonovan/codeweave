"""Synthetic role, count and input-roster checks only, never original-body evidence."""
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import fresh_runtime_matrix as F
import graph_navigation_profiles as GP
import graph_navigation_lane as GL
import library_probe as L
class MixedGraph(unittest.TestCase):
    def test_exact_registry_and_distinct_binding(self):
        p=GP.profiles()[GP.NAME]
        self.assertEqual(len(GP.INDEXED),20);self.assertEqual(len(GP.INLINE),7)
        self.assertEqual(p['sources'],{'graph':GP.SOURCE})
        self.assertEqual(p['sites']['graph'],GP.INDEXED+GP.INLINE)
        self.assertEqual(p['manifest'],'45557db0b1f7091e80e9a0b07c367bc8cb711a614a98cd100835890a0b82fe1b')
        self.assertTrue(F.is_navigation_mixed(GP.NAME))
        self.assertFalse(F.is_graph(GP.NAME) or F.is_probe(GP.NAME) or F.is_context(GP.NAME))
        self.assertEqual(F.binding_key(GP.NAME),'mixed_subject')
        expected={('graph',l) for l in GP.LINES}
        for name,spec in F.PROFILES.items():
            if name!=GP.NAME:self.assertFalse(expected & {(f,l) for f,ls in spec.get('sites',{}).items() for l in ls})
        stamp={'commit':'1'*40}
        with tempfile.TemporaryDirectory() as work:
            graph=Path(work)/'probe';graph.write_bytes(b'graph')
            member={'member_sha256':'5'*64}
            mixed={'member':member,'graph_probe_receipt':{'scope':F.GN.SCOPE,'probe_sha256':F.Q.digest(graph),'archive_member':member,'stamp':stamp}}
            self.assertEqual(F.binding_hash(GP.NAME,mixed),'5'*64);F.mixed_fence(GP.NAME,graph,mixed,stamp)
            with self.assertRaises(ValueError):F.binding_hash('project_policy',mixed)
            with self.assertRaises(ValueError):F.mixed_fence('project_policy',graph,mixed,stamp)
            with self.assertRaises(ValueError):F.mixed_fence(GP.NAME,None,mixed,stamp)
            bad=dict(mixed['graph_probe_receipt'],stamp={'commit':'2'*40})
            with self.assertRaises(ValueError):F.mixed_fence(GP.NAME,graph,dict(mixed,graph_probe_receipt=bad),stamp)
            graph.write_bytes(b'changed')
            with self.assertRaises(ValueError):F.mixed_fence(GP.NAME,graph,mixed,stamp)
    def test_exact_loop_runtime_ceiling_not_static_count(self):
        expected=[dict(file='graph.test.ts',line=445,title='loop',expect_sites=2),dict(file='graph.test.ts',line=439,title='ordinary',expect_sites=2)]
        observations={(r['file'],r['title']):{'status':'passed'} for r in expected}
        good=b'{"title":"loop","calls":8}\n{"title":"ordinary","calls":0}\n'
        r=GL.augment(observations,good,expected)
        self.assertEqual(r['graph.test.ts','loop']['observed_assertion_calls'],8)
        self.assertFalse(r['graph.test.ts','ordinary']['asserted'])
        self.assertEqual(expected[0]['expect_sites'],2)
        for bad in (good.replace(b'"calls":8',b'"calls":9'),good.replace(b'"calls":0',b'"calls":3'),good+good.splitlines()[0]+b'\n'):
            with self.assertRaises(ValueError):GL.augment(observations,bad,expected)
    def test_native_graph_lane_no_source_fallback_and_exact_private_paths(self):
        expected=[dict(file='graph.test.ts',title='Synthetic case',line=1,expect_sites=1)]
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);up=root/'upstream';up.mkdir();(up/'src').mkdir();(up/'node_modules').mkdir()
            exe=root/'codeweave';graph=root/'graph-query-probe'
            for native in (False,True):
                def refused(argv,**kwargs):
                    lane=kwargs['cwd'];env=kwargs['env']
                    self.assertEqual(F.source_inventory(lane.name,lane,up),
                        {'native_source_absent':True} if native else {'reference_source_link':str(up/'src')})
                    self.assertEqual(env['GRAPH_NAV_ASSERTIONS'],str(lane/GP.COUNT_NAME))
                    self.assertEqual(env.get('CODEWEAVE_GRAPH_PROBE'),str(graph) if native else None)
                    self.assertEqual(env['CODEWEAVE_BODY_BINARY'],str(exe))
                    cfg=json.loads((lane/'vitest.config.mjs').read_text().removeprefix('export default '))
                    self.assertEqual(cfg['resolve']['alias'],[{'find':a,'replacement':str(lane/'adapter.mjs')} for a in GP.profiles()[GP.NAME]['aliases']] if native else [])
                    if native:
                        for target,source in GP.COPIES.items():self.assertEqual((lane/target).read_bytes(),(F.V/source).read_bytes())
                    return subprocess.CompletedProcess(argv,1,b'',b'synthetic refusal')
                with self.assertRaisesRegex(RuntimeError,'reporter missing'):
                    GL.lane(root,up,exe,native,{'graph':b'// synthetic'},pattern='^unexecuted$',expected=expected,probe=graph if native else None,vitest_runner=refused)
            with self.assertRaisesRegex(ValueError,'authenticated owned'):
                GL.lane(root,up,exe,True,{'graph':b''},pattern='^x$',expected=expected)
    def test_input_roster_parallel_sites_and_bounded_refusal(self):
        node=shutil.which('node');self.assertIsNotNone(node)
        with tempfile.TemporaryDirectory() as work:
            root=Path(work)
            for target,source in GP.COPIES.items():shutil.copyfile(F.V/source,root/target)
            driver=root/'synthetic.mjs'
            driver.write_text('''
import assert from 'node:assert/strict';
import {inputGraph} from './adapter.mjs';
function n(id){return {id,kind:'function',name:id,qualifiedName:id,filePath:'src/'+id+'.ts',language:'typescript',startLine:1,endLine:10,startColumn:0,endColumn:0}}
const base=[{source:'A',target:'B',kind:'calls',line:1},{source:'A',target:'B',kind:'calls',line:2},{source:'A',target:'B',kind:'references',line:1},{source:'A',target:'A',kind:'calls'}];
function q(edges=base){return {getNodeById:id=>['A','B'].includes(id)?n(id):null,
 getIncomingEdges:id=>edges.filter(e=>e.target===id),getOutgoingEdges:id=>edges.filter(e=>e.source===id)}}
const input=inputGraph(q(),'A');
assert.equal(input.revision,'fixed-original');assert.equal(input.files.length,2);
assert.deepEqual(input.files.flatMap(f=>f.nodes).map(n=>n.id).sort(),['A','B']);
assert.deepEqual(input.files.flatMap(f=>f.edges).map(({provenance,...e})=>JSON.stringify(e)).sort(),base.map(e=>JSON.stringify(e)).sort());
for(const bad of [q([...base,base[0]]),q([...base,{source:'B',target:'MISSING',kind:'calls'}]),
 {...q(),getIncomingEdges:()=>[]},{...q(),getOutgoingEdges:()=>base},
 {...q(),getNodeById:id=>({...n(id),filePath:'../bad'})},
 {...q(),getNodeById:id=>({...n(id),get hidden(){throw Error('must not read')}})},
 {...q(),getOutgoingEdges:()=>Array.from({length:257},()=>base[0])}]){
 assert.throws(()=>inputGraph(bad,'A'),/BROKEN_GRAPH_NAVIGATION_TRANSPORT/);
}
''')
            run=subprocess.run([node,driver],cwd=root,capture_output=True,timeout=30)
            self.assertEqual(run.returncode,0,run.stderr.decode())
    def test_source_pin_refuses_before_node_invocation(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);d=root/'__tests__';d.mkdir();(d/'graph.test.ts').write_text('unreviewed')
            with self.assertRaises(ValueError):F.navigation_mixed_audit(GP.NAME,root,Path('/nonexistent/node'))
