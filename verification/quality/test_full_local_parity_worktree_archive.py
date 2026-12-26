"""Synthetic lifecycle/transport controls; never actual original or daemon evidence."""
import json
from pathlib import Path
import tempfile
import unittest
import shutil
import subprocess
import fresh_runtime_matrix as F
import checkout_archive_profiles as XP
import worktree_session_receipt as WT

def session_log(root,specs):
    rows=[{'kind':'registry','version':1}]
    for sid,(title,line,tools) in enumerate(specs,1):
        tree=root/'temp'/(('cg-wt-926-' if line==254 else 'cg-wt-tool-')+str(sid))
        start=tree if line==167 else tree/'wt'
        db=root/'temp'/('checkout-index-'+str(sid))/'native.sqlite'
        rows.append(dict(kind='open',sid=sid,title=title,pid=1000+sid,binary=str(root.parent/'codeweave'),
            argv=['--db',str(db),'--repo','r','serve','--mcp','--tools','all','--project-root',str(tree),'--worktree-start',str(start)],path='',git_protocol='file'))
        def frame(kind,value):
            rows.append(dict(kind=kind,sid=sid,frame=json.dumps(dict(jsonrpc='2.0',**value),separators=(',',':'))))
        def req(id,method,params):frame('request',dict(id=id,method=method,params=params))
        def resp(id,result):frame('response',dict(id=id,result=result))
        req(1,'initialize',dict(protocolVersion='2025-11-25',capabilities={},clientInfo=dict(name='worktree-verifier',version='1')))
        resp(1,dict(protocolVersion='2025-11-25',serverInfo={'name':'codeweave'}))
        frame('request',{'method':'notifications/initialized'})
        req(2,'tools/list',{});resp(2,{'tools':[{'name':t} for t in ('spannercg_status','spannercg_search','spannercg_explore')]})
        for i,tool in enumerate(tools,3):
            req(i,'tools/call',{'name':tool,'arguments':{} if tool=='spannercg_status' else {'query':'mainOnly'}})
            resp(i,{'content':[{'type':'text','text':'synthetic response; never product evidence'}]})
        rows.append(dict(kind='close',sid=sid,pid=1000+sid,code=0,signal=None,forced=False,stderr='',tail_bytes=0))
    rows.append({'kind':'complete','sessions':len(specs)})
    return b''.join(F.canonical(r)+b'\n' for r in rows)

class WorktreeArchive(unittest.TestCase):
    def test_exact_worktree_registry_and_local_only_role(self):
        p=XP.profiles()[XP.WORKTREE_NAME]
        self.assertEqual(p['sources'],{'worktree-detection':XP.WORKTREE_SOURCE})
        self.assertEqual(p['sites']['worktree-detection'],[74,81,86,92,96,102,108,157,167,173,181,254,334,343,349,358])
        self.assertEqual(p['manifest'],'25daf7b42b3895ff9a19dc2e6fda9cba6536046a93112e887420c5051440820f')
        self.assertEqual(p['count'],16);self.assertTrue(F.is_worktree(XP.WORKTREE_NAME));self.assertTrue(F.is_checkout(XP.WORKTREE_NAME))
        self.assertFalse(F.is_graph(XP.WORKTREE_NAME) or F.is_probe(XP.WORKTREE_NAME) or F.is_context(XP.WORKTREE_NAME))
        self.assertEqual(p['unsupported_contracts']['worktree-detection.test.ts',254],WT.LIVE_REBIND)
        self.assertEqual(F.binding_key(XP.WORKTREE_NAME),'member')
        self.assertEqual(F.XL.git_config(False),F.XL.GIT_CONFIG)
        self.assertEqual(F.XL.git_config(True),F.XL.GIT_CONFIG+b'[gc]\n autoDetach=false\n[maintenance]\n autoDetach=false\n')
    def test_same_process_two_calls_and_rebind_refusal(self):
        root=Path('/tmp/owned-fixture/native')
        expected=[dict(file='worktree-detection.test.ts',line=181,title='same'),dict(file='worktree-detection.test.ts',line=254,title='switch')]
        observations={(r['file'],r['title']):{'status':'passed'} for r in expected}
        good=session_log(root,[('same',181,['spannercg_search','spannercg_explore']),('switch',254,['spannercg_status'])])
        self.assertEqual(WT.classify(good,root,expected,observations),{('worktree-detection.test.ts','switch'):WT.LIVE_REBIND})
        incomplete=session_log(root,[('same',181,['spannercg_search']),('switch',254,['spannercg_status'])])
        self.assertIn(('worktree-detection.test.ts','same'),WT.classify(incomplete,root,expected,observations))
        duplicate=session_log(root,[('same',181,['spannercg_search']),('same',181,['spannercg_search','spannercg_explore']),('switch',254,['spannercg_status'])])
        with self.assertRaises(ValueError):WT.classify(duplicate,root,expected,observations)
        rows=[json.loads(line) for line in good.splitlines()]
        for fault in ('foreign-binary','path-reenabled','wrong-start','changed-pid','wrong-title','missing-close'):
            clone=json.loads(json.dumps(rows));op=next(r for r in clone if r['kind']=='open');end=next(r for r in clone if r['kind']=='close')
            if fault=='foreign-binary':op['binary']='/tmp/not-bound'
            elif fault=='path-reenabled':op['path']='/usr/bin'
            elif fault=='wrong-start':op['argv'][11]=op['argv'][9]
            elif fault=='changed-pid':end['pid']+=1
            elif fault=='wrong-title':op['title']='foreign'
            elif fault=='missing-close':clone.remove(end)
            with self.subTest(fault=fault),self.assertRaises(ValueError):WT.classify(b''.join(F.canonical(r)+b'\n' for r in clone),root,expected,observations)
        for fault in ('forced','bad-negotiation','wrong-tool','bad-json','unmatched-response'):
            clone=json.loads(json.dumps(rows));end=next(r for r in clone if r['kind']=='close')
            if fault=='forced':end['forced']=True
            elif fault=='bad-negotiation':
                row=next(r for r in clone if r['kind']=='response');v=json.loads(row['frame']);v['result']['protocolVersion']='wrong';row['frame']=json.dumps(v)
            elif fault=='wrong-tool':
                row=next(r for r in clone if r['kind']=='request' and 'tools/call' in r['frame']);v=json.loads(row['frame']);v['params']['name']='unknown';row['frame']=json.dumps(v)
            elif fault=='bad-json':next(r for r in clone if r['kind']=='response')['frame']='{}'
            elif fault=='unmatched-response':
                row=next(r for r in clone if r['kind']=='response');v=json.loads(row['frame']);v['id']=999;row['frame']=json.dumps(v)
            reasons=WT.classify(b''.join(F.canonical(r)+b'\n' for r in clone),root,expected,observations)
            self.assertIn(('worktree-detection.test.ts','same'),reasons,fault)
    def test_topology_requires_actual_operations_and_private_paths(self):
        root=Path('/tmp/fixture/native');tree=root/'temp/cg-wt-main-1'
        expected=[{'file':'worktree-detection.test.ts','title':'topology','line':74}]
        obs={('worktree-detection.test.ts','topology'):{'status':'passed'}}
        event={'kind':'topology','title':'topology','start':str(tree/'wt'),'index':str(tree),'result':{'working':None,'indexed':None,'mismatch':None,'warning':None}}
        def log(events):return b''.join(F.canonical(r)+b'\n' for r in [{'kind':'registry','version':1},*events,{'kind':'complete','sessions':0}])
        self.assertEqual(WT.classify(log([event]),root,expected,obs),{})
        self.assertIn(('worktree-detection.test.ts','topology'),WT.classify(log([]),root,expected,obs))
        with self.assertRaises(ValueError):WT.classify(log([dict(event,start='/other')]),root,expected,obs)
    def test_private_missing_leaf_and_no_live_restart_synthetic(self):
        node=shutil.which('node');self.assertIsNotNone(node)
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);private=root/'private';private.mkdir()
            for target,source in XP.profiles()[XP.WORKTREE_NAME]['copies'].items():shutil.copyfile(F.V/source,root/target)
            driver=root/'synthetic.mjs'
            driver.write_text('''
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {privatePath,CodeGraph,ToolHandler} from './adapter.mjs';
const a=path.join(process.env.TMPDIR,'a'),b=path.join(process.env.TMPDIR,'b');
fs.mkdirSync(a);fs.mkdirSync(b);
assert.equal(privatePath(path.join(a,'missing')),path.join(a,'missing'));
assert.throws(()=>privatePath(path.dirname(process.env.TMPDIR)),/foreign fixture path/);
fs.symlinkSync(path.dirname(process.env.TMPDIR),path.join(a,'foreign'));
assert.throws(()=>privatePath(path.join(a,'foreign','missing')),/unsafe fixture path/);
const ga=new CodeGraph(a),gb=new CodeGraph(b),handler=new ToolHandler(ga);
// This synthetic is an API guard only; no native session or result is created.
handler.session={};
assert.throws(()=>handler.setDefaultCodeGraph(gb),/UNSUPPORTED_WORKTREE_LIVE_REBIND/);
assert.equal(handler.graph,ga);
handler.session=null;ga.destroy();gb.destroy();
''')
            run=subprocess.run([node,driver],cwd=root,env={'TMPDIR':str(private),'PATH':str(Path(node).parent)+':/usr/bin:/bin'},capture_output=True,timeout=30)
            self.assertEqual(run.returncode,0,run.stderr.decode())
