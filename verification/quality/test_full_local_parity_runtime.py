"""Synthetic receipt validation only. Never count fixture outcomes as actual runs."""
import base64
import copy
import json
from pathlib import Path
import shutil
import subprocess
import unittest
from unittest.mock import patch
import fresh_runtime_matrix as F


def encoded(raw):
    return {'sha256':F.Q.sha(raw),'base64':base64.b64encode(raw).decode()}

class RuntimeRegistry(unittest.TestCase):
    def setUp(self):
        # Historical evidence is used solely for original identities, not results.
        self.receiver=json.loads((F.V/'quality/8ec7594/p16-receivers.json').read_text())
        self.value=json.loads((F.V/'value_bindings/candidate.json').read_text())
        self.policy=json.loads((F.V/'project_policy/candidate.json').read_text())
        self.config=json.loads((F.V/'project_config/observed.json').read_text())
        self.config_package=b'{}';self.config_launcher=(F.V/'project_config/launcher.cjs').read_bytes()
        self.build={'dist_files':{'bin/codegraph.js':{'sha256':'f'*64}}}
        self.node=Path(shutil.which('node')).resolve()
        self.up=F.V.parent
        self.exe=self.node
        self.stamp={'commit':'7'*40,'run_attempt':'3','run_id':'9','repository':'zanedonovan/codeweave','upstream':F.Q.PIN}
        self.member={'member_sha256':'5'*64};self.fence='a'*64
        self.drivers={v:'b'*64 for v in set().union(*(p['copies'].values() for p in F.PROFILES.values()))}
        self.drivers['project_config/launcher.cjs']=F.Q.sha(self.config_launcher)
        self.drivers['batch_reads/status.cjs']=F.Q.digest(F.V/'batch_reads/status.cjs')
        self.drivers['quality/public-mcp-state.mjs']=F.Q.digest(F.HERE/'public-mcp-state.mjs')

    def fixture(self,profile,failures=None,expected=None,matchers=None,subject=None,context_calls=None,worktree_log=None,public_mcp_log=None):
        if expected is None:
            source={'receiver':self.receiver,'value':self.value,'project_policy':self.policy,'project_config':self.config}[profile]
            expected=[F.Q.signature(r) for r in source['cases']]
        binding=subject if F.is_probe(profile) or F.is_navigation_mixed(profile) or F.is_scip_inspection(profile) else self.member
        spec=F.PROFILES[profile];rows=[];lanes=[];sites={}
        for r in expected:
            site={'source_sha256':spec['sources'][r['file'].removesuffix('.test.ts')],'bucket':'local-primary','line':r['line'],'end':r['line']+20}
            if r.get('parameter_id') is not None:site['dynamic']=True
            else:site['full_title']=r['title']
            sites['__tests__/'+r['file'],r['line']]=site
        spans=[]
        for (f,l),r in {(r['file'],r['line']):r for r in expected}.items():
            m=[]
            if profile=='receiver' and l==1970:m=[{'matcher_start':[1985,11],'matcher_end':[1985,26]}]
            if profile=='receiver' and l==2115:m=[{'matcher_start':[2131,60],'matcher_end':[2131,69]}]
            if profile=='project_policy' and f=='include-config.test.ts' and l==57:m=[{'matcher_start':[58,38],'matcher_end':[58,45]}]
            if profile=='project_config' and f=='index-command.test.ts' and l==82:m=[{'matcher_start':[97,17],'matcher_end':[97,24]}]
            if matchers is not None:m=matchers.get((f,l),[])
            spans.append({'file':f,'line':l,'expect_sites':r['expect_sites'],'matchers':m})
        raw_maps={}
        for label in ('reference','native'):
            root=Path('/tmp/runtime-fixture')/label;items={};count=0
            for r in expected:
                case={'fullName':r['title'],'status':'passed'}
                failure=(failures or {}).get(r['title']) if label=='native' else None
                if failure:
                    case.update(status='failed',failureMessages=[failure]);count+=1
                items.setdefault(r['file'],[]).append(case)
            result={'testResults':[{'name':str(root/'__tests__'/f),'status':'failed' if any(r['status']=='failed' for r in tests) else 'passed','assertionResults':tests} for f,tests in items.items()],
                    'success':count==0,'numFailedTests':count,'numPassedTests':len(expected)-count}
            rc=int(bool(count));pid=123 if label=='reference' else 456
            service={'status':'owned_service_closed','mainPid':pid,'beforeExitCode':rc,'beforeExit':'3','beforeExitProcessCode':rc,
                     'service':[{'pid':pid+1,'parent':pid,'command':str(self.up/'node_modules/@esbuild/linux-x64/bin/esbuild'),'args':['--service=0.21.5','--ping'],'spawnCall':'1','spawn':'2',
                                 'exit':{'code':0,'signal':None,'at':'5'},'close':{'code':0,'signal':None,'at':'6'}}], 'stopCalled':True,'stopAt':'4','processCodeAfter':rc}
            argv,config=F.exact_command(profile,label,root,self.up,self.node,expected)
            raw={'actual.stdout':b'','actual.stderr':b'','result.json':F.canonical(result),'esbuild-lifecycle.json':F.canonical(service),'assertions.mjs':F.setup_bytes(profile),
                 'vitest.config.mjs':b'export default '+F.canonical(config)}
            if F.is_context(profile):
                raw[F.CP.COUNT_NAME]=b''.join(F.canonical({'title':r['title'],'calls':(context_calls or {}).get((label,r['title']),r['expect_sites'])})+b'\n' for r in expected)
            if F.is_navigation_mixed(profile):
                raw[F.GP.COUNT_NAME]=b''.join(F.canonical({'title':r['title'],'calls':(context_calls or {}).get((label,r['title']),r['expect_sites'])})+b'\n' for r in expected)
            if F.is_scip_inspection(profile):
                raw[F.SP.COUNT_NAME]=b''.join(F.canonical({'title':r['title'],'calls':(context_calls or {}).get((label,r['title']),r['expect_sites'])})+b'\n' for r in expected)
            if F.is_checkout(profile):
                raw[F.XP.COUNT_NAME]=b''.join(F.canonical({'title':r['title'],'calls':(context_calls or {}).get((label,r['title']),r['expect_sites']+F.XL.hook_count(r))})+b'\n' for r in expected)
                raw['fixture.gitconfig']=F.XL.git_config(F.is_worktree(profile) or F.is_directory_scope(profile))
                if F.is_worktree(profile) and label=='native':raw[F.WT.SESSION_LOG]=worktree_log
            if F.is_public_mcp(profile):
                raw[F.MP.COUNT_NAME]=b''.join(F.canonical({'title':r['title'],'calls':(context_calls or {}).get((label,r['title']),r['expect_sites']+F.MP.HELPER_ASSERTIONS.get((r['file'],r['line']),0))})+b'\n' for r in expected)
                raw['public-mcp-state.mjs']=(F.HERE/'public-mcp-state.mjs').read_bytes()
                if label=='native':raw[F.MP.TRACE_NAME]=public_mcp_log
            fixture=None
            if spec.get('requires_reference_build'):
                launcher=(F.V/spec['launcher']).read_bytes() if spec.get('launcher') else self.config_launcher
                raw['fixture.package.json']=self.config_package;fixture={'package_sha256':F.Q.sha(self.config_package)}
                if label=='reference':fixture['reference_dist_link']=str(self.up/'dist')
                else:
                    raw.update({'fixture.launcher.cjs':launcher,'fixture.launcher.package.json':F.CONFIG_LAUNCHER_PACKAGE});fixture.update(launcher_sha256=F.Q.sha(launcher),launcher_package_sha256=F.Q.sha(F.CONFIG_LAUNCHER_PACKAGE))
            lanes.append(dict(label=label,cwd=str(root),argv=argv,**{F.copy_key(profile):F.binding_hash(profile,binding)},ownership=dict(actual_rc=rc,timed_out=False,leader_identity={'pid':pid},ownership_verified=True,adopted=[],owned_drain=True),
                              copied_driver_sha256={k:self.drivers[v] for k,v in spec['copies'].items()} if label=='native' else {},raw={k:encoded(v) for k,v in raw.items()}))
            if fixture is not None:lanes[-1]['project_config_fixture']=fixture
            if F.needs_source_audit(profile):lanes[-1]['source_inventory']={'native_source_absent':True} if label=='native' else {'reference_source_link':str(self.up.resolve()/'src')}
            if F.is_context(profile):lanes[-1]['context_environment']=F.CL.environment(root,'default')
            if F.is_public_mcp(profile):
                lanes[-1].update(public_mcp_environment=F.ML.environment(root),public_mcp_member_path=str(root.parent/'codeweave'),public_mcp_state_sha256=self.drivers['quality/public-mcp-state.mjs'])
            if F.is_checkout(profile):lanes[-1].update(checkout_environment=F.XL.environment(root,F.is_worktree(profile),spec.get('publication_role')),checkout_member_path=str(root.parent/'codeweave'))
            if F.is_navigation_mixed(profile):
                graph=root.parent/'graph-query-probe' if label=='native' else None
                lanes[-1]['graph_environment']=F.GL.environment(root,graph)
                lanes[-1]['copied_member_path']=str(root.parent/'codeweave')
                if graph is not None:lanes[-1].update(copied_graph_probe_path=str(graph),copied_graph_probe_sha256=F.mixed_hash(binding,self.stamp))
            if F.is_scip_inspection(profile):
                probe=root.parent/'scip-inspection-probe' if label=='native' else None
                lanes[-1]['scip_environment']=F.SL.environment(root,probe)
                lanes[-1]['scip_member_path']=str(root.parent/'codeweave')
                if probe is not None:lanes[-1].update(copied_scip_probe_path=str(probe),copied_scip_probe_sha256=F.scip_hash(binding,self.stamp))
            base=F.load('test_runtime_lane',F.V/'portable_bodies/run.py')
            raw_maps[label]=base.checked_cases(result,rc,'',root.parent,len(expected),tuple(spec['sources']),suite_root=root/'__tests__' if spec.get('exact_nested_paths') else None)
            if F.is_context(profile):raw_maps[label]=F.CL.augment(raw_maps[label],raw[F.CP.COUNT_NAME],expected)
            if F.is_navigation_mixed(profile):raw_maps[label]=F.GL.augment(raw_maps[label],raw[F.GP.COUNT_NAME],expected)
            if F.is_scip_inspection(profile):raw_maps[label]=F.SL.augment(raw_maps[label],raw[F.SP.COUNT_NAME],expected)
            if F.is_checkout(profile):raw_maps[label]=F.XL.augment(raw_maps[label],raw[F.XP.COUNT_NAME],expected)
            if F.is_public_mcp(profile):
                raw_maps[label]=F.ML.augment(raw_maps[label],raw[F.MP.COUNT_NAME],expected)
                if label=='native':
                    wire=F.ML.trace(raw[F.MP.TRACE_NAME],expected,root)
                    raw_maps[label]={k:dict(v,observed_public_session=k[1] in wire) for k,v in raw_maps[label].items()}
        if profile=='receiver':
            binder=F.load('test_runtime_binder',F.V/'resolution_bodies/run.py');rows=binder.bind(expected,raw_maps['reference'],raw_maps['native'])
        elif 'sites' in spec:
            rows=[dict(**r,reference=raw_maps['reference'][r['file'],r['title']],rust=raw_maps['native'][r['file'],r['title']]) for r in expected]
        else:
            for r in expected:
                k=r['file'],r['title'];nat=dict(raw_maps['native'][k]);nat['phase']='body_asserted' if nat['status']=='passed' else ('native_extraction_refused' if 'snapshot unchanged on error' in nat['failure'] else 'body_assertion_failed')
                rows.append(dict(**r,reference=raw_maps['reference'][k],rust=nat))
        bundle=dict(profile=profile,stamp=self.stamp,**{F.binding_key(profile):binding},status='complete',input_before=self.fence,input_after=self.fence,
                    expected=expected,assertion_spans=spans,driver_sha256=self.drivers,report={'upstream':F.Q.PIN,F.report_key(profile):F.binding_hash(profile,binding),'cases':rows},lanes=lanes)
        if spec.get('requires_reference_build'):
            bundle['reference_build']=self.build;bundle['report'].update(package_sha256=F.Q.sha(self.config_package),reference_launcher_sha256=self.build['dist_files']['bin/codegraph.js']['sha256'])
        if F.is_extraction(profile):
            bundle['extraction_audit']={'synthetic':True};bundle['report'].update(source_sha256=spec['sources']['extraction'],scope='candidate-library-probe (not packaged CLI)')
        if F.is_route(profile):
            bundle['route_audit']={'synthetic':True};bundle['report'].update(source_sha256=spec['sources'],scope='candidate-route-probe (not packaged CLI or extraction probe)')
        if F.is_utility(profile) or F.is_preparse(profile):
            bundle['utility_audit']={'synthetic':True};bundle['report'].update(source_sha256=spec['sources'],scope='candidate-library-probe source utilities (not packaged CLI)')
        if F.is_core(profile):
            bundle['core_audit']={'synthetic':True};bundle['report'].update(source_sha256=spec['sources'],scope='candidate-core-query-probe query syntax and ranking (not packaged CLI)')
        if F.is_import_catalog(profile):
            bundle['import_catalog_audit']={'synthetic':True};bundle['report'].update(source_sha256=spec['sources'],scope=F.import_catalog_profiles.SCOPE)
        if F.is_graph(profile):
            bundle['graph_audit']={'synthetic':True};bundle['report'].update(source_sha256=spec['sources'],scope='archive-cli; source-driven project graph navigation (not library probe)')
        if F.is_context(profile):
            bundle['context_audit']={'synthetic':True};bundle['context_retention']='default';bundle['report'].update(source_sha256=spec['sources'],scope=F.CP.SCOPE,context_retention='default')
        if F.is_navigation_mixed(profile):
            bundle['mixed_audit']={'synthetic':True};bundle['report'].update(source_sha256=spec['sources'],scope=F.GP.SCOPE,graph_probe_sha256=F.mixed_hash(binding,self.stamp))
        if F.is_scip_inspection(profile):
            bundle['scip_audit']={'synthetic':True};bundle['report'].update(source_sha256=spec['sources'],scope=F.SP.SCOPE,scip_probe_sha256=F.scip_hash(binding,self.stamp))
        if F.is_checkout(profile):
            bundle['checkout_audit']={'synthetic':True};bundle['report'].update(source_sha256=spec['sources'],scope=spec['scope'])
        if F.is_public_mcp(profile):
            bundle['public_mcp_audit']={'synthetic':True};bundle['report'].update(source_sha256=spec['sources'],scope=F.MP.SCOPE)
        return bundle,sites

    def validate(self,profile,bundle,sites,other=(),subject=None):
        with patch.object(F,'input_fence',return_value=self.fence),patch.object(F,'driver_hashes',return_value=self.drivers),patch.object(F,'assertion_spans',return_value=bundle['assertion_spans']),patch.dict(F.PACKAGE,{'package.json':F.Q.sha(self.config_package)}),patch.object(F,'extraction_audit',return_value={'synthetic':True}),patch.object(F,'graph_audit',return_value={'synthetic':True}),patch.object(F,'route_audit',return_value={'synthetic':True}),patch.object(F,'utility_audit',return_value={'synthetic':True}),patch.object(F,'core_audit',return_value={'synthetic':True}),patch.object(F,'import_catalog_audit',return_value={'synthetic':True}),patch.object(F,'context_audit',return_value={'synthetic':True}),patch.object(F,'navigation_mixed_audit',return_value={'synthetic':True}),patch.object(F,'scip_inspection_audit',return_value={'synthetic':True}),patch.object(F,'checkout_audit',return_value={'synthetic':True}),patch.object(F,'public_mcp_audit',return_value={'synthetic':True}):
            return F.validate(bundle,profile=profile,stamp=self.stamp,member=subject if F.is_probe(profile) or F.is_navigation_mixed(profile) or F.is_scip_inspection(profile) else self.member,sites=sites,other=other,up=self.up,exe=self.exe,reference_build=self.build if F.PROFILES[profile].get('requires_reference_build') else None,graph_exe=self.exe if F.is_navigation_mixed(profile) else None,scip_exe=self.exe if F.is_scip_inspection(profile) else None)

    def test_public_mcp_role_binds_actual_trace_and_rejects_foreign_receipts(self):
        from test_public_mcp_lane import PublicMcp
        root,case,row=PublicMcp().row()
        # Synthetic wire fixture deliberately separate from actual hosted evidence.
        row=json.loads(json.dumps(row).replace('/tmp/candidate/native','/tmp/runtime-fixture/native').replace('/tmp/candidate/codeweave','/tmp/runtime-fixture/codeweave'))
        # Publication stdout contains only revision/repo; exact transmitted raw frames are unchanged.
        case=dict(case,condition=None,parameter_id=None,parameter_origin=None)
        expected=[case];profile='public-mcp-synthetic'
        spec=dict(F.PROFILES[F.MP.NODE],sites={'node-file-view':[66]},count=1,declarations=1,
                  manifest=F.Q.sha(F.canonical(expected)))
        log=F.canonical(row)+b'\n'
        with patch.dict(F.PROFILES,{profile:spec}):
            b,sites=self.fixture(profile,expected=expected,public_mcp_log=log)
            accepted,excluded=self.validate(profile,b,sites)
            self.assertEqual(set(accepted),{('__tests__/node-file-view.test.ts',66)})
            self.assertFalse(excluded)
            for fault in ('foreign-role','wrong-environment','wrong-member','wrong-audit','foreign-reference-trace','missing-native-trace','wrong-state','wrong-trace'):
                x=copy.deepcopy(b)
                if fault=='foreign-role':x['subject']={'scope':'candidate-library-probe','probe_sha256':'5'*64}
                elif fault=='wrong-environment':x['lanes'][1]['public_mcp_environment']['PUBLIC_MCP_TRACE']='/tmp/other.jsonl'
                elif fault=='wrong-member':x['lanes'][1]['public_mcp_member_path']='/tmp/other'
                elif fault=='wrong-audit':x['public_mcp_audit']={'synthetic':False}
                elif fault=='foreign-reference-trace':x['lanes'][0]['raw'][F.MP.TRACE_NAME]=encoded(log)
                elif fault=='missing-native-trace':del x['lanes'][1]['raw'][F.MP.TRACE_NAME]
                elif fault=='wrong-state':x['lanes'][1]['raw']['public-mcp-state.mjs']=encoded(b'wrong')
                else:
                    bad=copy.deepcopy(row);bad['revision']='foreign';x['lanes'][1]['raw'][F.MP.TRACE_NAME]=encoded(F.canonical(bad)+b'\n')
                with self.subTest(fault=fault),self.assertRaises((ValueError,KeyError)):self.validate(profile,x,sites)
            x,sites=self.fixture(profile,expected=expected,public_mcp_log=b'')
            accepted,excluded=self.validate(profile,x,sites)
            self.assertFalse(accepted)
            self.assertEqual(excluded['__tests__/node-file-view.test.ts',66][0]['qualification_reason'],'no complete actual public MCP session')

    def test_worktree_original_pair_requires_actual_same_session_and_refuses_live_switch(self):
        from test_full_local_parity_worktree_archive import session_log
        profile='worktree-synthetic'
        expected=[dict(file='worktree-detection.test.ts',line=l,title=t,expect_sites=1,condition=None,parameter_id=None,parameter_origin=None)
                  for l,t in [(181,'same session'),(254,'live rebind')]]
        spec=dict(F.PROFILES[F.XP.WORKTREE_NAME],sites={'worktree-detection':[181,254]},count=2,declarations=2,
                  manifest=F.Q.sha(F.canonical(sorted(expected,key=lambda x:(x['file'],x['title'])))))
        root=Path('/tmp/runtime-fixture/native')
        with patch.dict(F.PROFILES,{profile:spec}):
            log=session_log(root,[('same session',181,['spannercg_search','spannercg_explore']),('live rebind',254,['spannercg_status'])])
            b,s=self.fixture(profile,expected=expected,worktree_log=log)
            accepted,excluded=self.validate(profile,b,s)
            self.assertEqual(set(accepted),{('__tests__/worktree-detection.test.ts',181)})
            self.assertEqual(excluded['__tests__/worktree-detection.test.ts',254][0]['qualification_reason'],F.WT.LIVE_REBIND)
            # Same original reporter and positive assertion count, but only
            # one actual native call in the session: no same-session credit.
            incomplete=session_log(root,[('same session',181,['spannercg_search']),('live rebind',254,['spannercg_status'])])
            x=copy.deepcopy(b);x['lanes'][1]['raw'][F.WT.SESSION_LOG]=encoded(incomplete)
            accepted,excluded=self.validate(profile,x,s)
            self.assertFalse(accepted)
            self.assertIn('unqualified actual worktree MCP session',excluded['__tests__/worktree-detection.test.ts',181][0]['qualification_reason'])
            for fault in ('missing-log','reference-log','missing-environment','old-git-config','detached-maintenance','disabled-maintenance'):
                x=copy.deepcopy(b)
                if fault=='missing-log':del x['lanes'][1]['raw'][F.WT.SESSION_LOG]
                elif fault=='reference-log':x['lanes'][0]['raw'][F.WT.SESSION_LOG]=encoded(log)
                elif fault=='missing-environment':del x['lanes'][1]['checkout_environment']['WORKTREE_SESSION_LOG']
                elif fault=='old-git-config':x['lanes'][1]['raw']['fixture.gitconfig']=encoded(F.XL.GIT_CONFIG)
                elif fault=='detached-maintenance':x['lanes'][1]['raw']['fixture.gitconfig']=encoded(F.XL.FOREGROUND_GIT_CONFIG.replace(b'autoDetach=false',b'autoDetach=true'))
                elif fault=='disabled-maintenance':x['lanes'][1]['raw']['fixture.gitconfig']=encoded(F.XL.FOREGROUND_GIT_CONFIG+b'[maintenance]\n auto=false\n')
                with self.subTest(fault=fault),self.assertRaises((ValueError,KeyError)):self.validate(profile,x,s)

    def test_checkout_caught_transport_refusal_is_not_a_raw_assertion_pair(self):
        profile='checkout-scope-synthetic'
        expected=[dict(file='extraction.test.ts',line=l,title=t,expect_sites=1,condition=None,parameter_id=None,parameter_origin=None)
                  for l,t in [(7258,'Caught transport'),(7279,'Caught CLI exit'),(7296,'Caught unsupported'),(7310,'Genuine native mismatch')]]
        spec=dict(F.PROFILES[F.XP.SCOPE_NAME],sites={'extraction':[7258,7279,7296,7310]},count=4,declarations=4,
                  manifest=F.Q.sha(F.canonical(sorted(expected,key=lambda x:(x['file'],x['title'])))))
        matchers={('extraction.test.ts',r['line']):[{'matcher_start':[r['line']+1,5],'matcher_end':[r['line']+1,12]}] for r in expected}
        failures={r['title']:f"AssertionError: expected [Function] to not throw an error\n at /tmp/runtime-fixture/native/__tests__/extraction.test.ts:{r['line']+1}:5" for r in expected}
        with patch.dict(F.PROFILES,{profile:spec}):
            b,s=self.fixture(profile,failures,expected,matchers)
            raw=b['lanes'][1]['raw'];reporter=json.loads(F.unblob(raw['result.json']))
            markers={'Caught transport':'BROKEN_CHECKOUT_TRANSPORT: invalid JSON',
                     'Caught CLI exit':'CHECKOUT_CLI_NONZERO: exit 7: refused',
                     'Caught unsupported':'UNSUPPORTED_CHECKOUT_DIRECTORY_EXPORT'}
            for case in reporter['testResults'][0]['assertionResults']:
                # Existing short failure summary and original first matcher
                # frame remain byte-identical; only the full raw reporter
                # exposes the caught facade error in a later failure message.
                if case['fullName'] in markers:case['failureMessages'].append(markers[case['fullName']])
            raw['result.json']=encoded(F.canonical(reporter))
            accepted,excluded=self.validate(profile,b,s)
            self.assertEqual(set(accepted),{('__tests__/extraction.test.ts',7310)})
            self.assertEqual(accepted['__tests__/extraction.test.ts',7310]['native_raw'],'failed')
            self.assertEqual(set(excluded),{('__tests__/extraction.test.ts',7258),('__tests__/extraction.test.ts',7279),('__tests__/extraction.test.ts',7296)})
            for label in ('reference','native'):
                for config in (F.XL.GIT_CONFIG,F.XL.FOREGROUND_GIT_CONFIG.replace(b'autoDetach=false',b'autoDetach=true'),F.XL.FOREGROUND_GIT_CONFIG+b'[gc]\n auto=0\n'):
                    x=copy.deepcopy(b)
                    next(lane for lane in x['lanes'] if lane['label']==label)['raw']['fixture.gitconfig']=encoded(config)
                    with self.subTest(label=label,config=config),self.assertRaises(ValueError):self.validate(profile,x,s)
            for k,group in excluded.items():
                row=group[0];self.assertEqual(row['native_raw'],'failed')
                self.assertEqual(row['native_outcome']['observed_body_assertion_calls'],1)
                self.assertFalse(row['assertion_qualified'])
                self.assertEqual(row['qualification_reason'],
                    'checkout CLI nonzero exit; product disposition unqualified' if k[1]==7279 else 'checkout transport unavailable or invariant refused')

    def test_checkout_setup_assertion_cannot_qualify_body_and_git_scope_is_bound(self):
        profile='checkout-sync-synthetic'
        expected=[dict(file='sync.test.ts',line=l,title=t,expect_sites=1,condition=None,parameter_id=None,parameter_origin=None)
                  for l,t in [(481,'Synthetic red'),(588,'Setup-only assertion'),(603,'Body green'),(619,'Zero native')]]
        spec=dict(F.PROFILES[F.XP.SYNC_NAME],sites={'sync':[481,588,603,619]},count=4,declarations=4,
                  manifest=F.Q.sha(F.canonical(sorted(expected,key=lambda x:(x['file'],x['title'])))))
        matchers={('sync.test.ts',r['line']):[{'matcher_start':[r['line']+1,5],'matcher_end':[r['line']+1,12]}] for r in expected}
        failures={'Synthetic red':'AssertionError: expected 0 to be 1\n at /tmp/runtime-fixture/native/__tests__/sync.test.ts:482:5',
                  'Setup-only assertion':'AssertionError: expected [] to contain run\n at /tmp/runtime-fixture/native/__tests__/sync.test.ts:580:5'}
        with patch.dict(F.PROFILES,{profile:spec}):
            b,s=self.fixture(profile,failures,expected,matchers,context_calls={
                ('native','Setup-only assertion'):1,('native','Zero native'):0})
            accepted,excluded=self.validate(profile,b,s)
            self.assertEqual(set(accepted),{('__tests__/sync.test.ts',481),('__tests__/sync.test.ts',603)})
            self.assertEqual(set(excluded),{('__tests__/sync.test.ts',588),('__tests__/sync.test.ts',619)})
            self.assertEqual(accepted['__tests__/sync.test.ts',481]['native_raw'],'failed')
            self.assertEqual(accepted['__tests__/sync.test.ts',603]['native_raw'],'passed')
            for g in excluded.values():self.assertEqual(g[0]['qualification_reason'],'zero observed checkout body assertion calls (including setup-only)')
            for fault in ('git-protocol','other-home','copy-path','git-config','foreground-git-config','foreign-source','wrong-role','wrong-audit'):
                x=copy.deepcopy(b)
                if fault=='git-protocol':x['lanes'][1]['checkout_environment']['GIT_ALLOW_PROTOCOL']='https'
                elif fault=='other-home':x['lanes'][1]['checkout_environment']['HOME']='/tmp/not-bound'
                elif fault=='copy-path':x['lanes'][1]['checkout_member_path']='/tmp/unbound'
                elif fault=='git-config':x['lanes'][1]['raw']['fixture.gitconfig']=encoded(b'[credential]\n helper = foreign\n')
                elif fault=='foreground-git-config':x['lanes'][1]['raw']['fixture.gitconfig']=encoded(F.XL.FOREGROUND_GIT_CONFIG)
                elif fault=='foreign-source':x['lanes'][1]['source_inventory']={'reference_source_link':'unknown'}
                elif fault=='wrong-role':x['report']['scope']=F.XP.SCOPE_RECEIPT
                elif fault=='wrong-audit':x['checkout_audit']={'synthetic':False}
                with self.subTest(fault=fault),self.assertRaises((ValueError,KeyError)):self.validate(profile,x,s)
            with self.assertRaises(ValueError):self.validate(profile,b,s,other={('__tests__/sync.test.ts',603):{}})

    def test_publication_nested_and_status_raw_qualification(self):
        for role,file,lines in (('pipeline','integration/full-pipeline',[93,187]),('status','status-json',[64,81])):
            profile='publication-'+role+'-synthetic'
            filename=file+'.test.ts'
            expected=[dict(file=filename,line=l,title=t,expect_sites=2,condition=None,parameter_id=None,parameter_origin=None)
                      for l,t in zip(lines,['Synthetic pass','Synthetic second'])]
            spec=dict(F.PROFILES['publication-'+role],sites={file:lines},count=2,declarations=2,
                      manifest=F.Q.sha(F.canonical(sorted(expected,key=lambda x:(x['file'],x['title'])))))
            matchers={(filename,r['line']):[{'matcher_start':[r['line']+1,5],'matcher_end':[r['line']+1,12]}] for r in expected}
            frame=f'/tmp/runtime-fixture/native/__tests__/{filename}:{lines[1]+1}:5'
            message=('CHECKOUT_CLI_NONZERO: exit 1: actual parse refusal' if role=='pipeline' else 'AssertionError: expected 0.1.0 to be 0.1.19')+'\n at '+frame
            with patch.dict(F.PROFILES,{profile:spec}):
                b,sites=self.fixture(profile,{'Synthetic second':message},expected,matchers,
                    context_calls={('native','Synthetic second'):0} if role=='pipeline' else None)
                accepted,excluded=self.validate(profile,b,sites)
                first=('__tests__/'+filename,lines[0]);second=('__tests__/'+filename,lines[1])
                self.assertEqual(accepted[first]['native_raw'],'passed')
                if role=='pipeline':
                    self.assertEqual(set(excluded),{second})
                    self.assertEqual(excluded[second][0]['qualification_reason'],'checkout CLI nonzero exit; product disposition unqualified')
                else:
                    self.assertEqual(accepted[second]['native_raw'],'failed')
                    self.assertFalse(excluded)
                # Passing one of two expected sites is not a qualified pair.
                # Exercise each lane independently; retain the genuine early red.
                for lane in ('reference','native'):
                    short,short_sites=self.fixture(profile,{'Synthetic second':message},expected,matchers,
                        context_calls={(lane,'Synthetic pass'):1,('native','Synthetic second'):0 if role=='pipeline' else 1})
                    partial,unqualified=self.validate(profile,short,short_sites)
                    self.assertNotIn(first,partial)
                    self.assertEqual(unqualified[first][0]['qualification_reason'],'incomplete observed publication assertions in passing body')
                    if role=='status':self.assertEqual(partial[second]['native_raw'],'failed')
                    else:self.assertEqual(unqualified[second][0]['qualification_reason'],'checkout CLI nonzero exit; product disposition unqualified')
                x=copy.deepcopy(b);x['lanes'][1]['checkout_environment']['P238_PROFILE']='foreign'
                with self.assertRaises(ValueError):self.validate(profile,x,sites)
                x=copy.deepcopy(b);reporter=json.loads(F.unblob(x['lanes'][1]['raw']['result.json']))
                reporter['testResults'][0]['name']='/tmp/runtime-fixture/reference/__tests__/'+filename
                x['lanes'][1]['raw']['result.json']=encoded(F.canonical(reporter))
                with self.assertRaises(ValueError):self.validate(profile,x,sites)
                if role=='status':
                    x=copy.deepcopy(b);x['lanes'][1]['raw']['fixture.launcher.cjs']=encoded(self.config_launcher)
                    with self.assertRaises(ValueError):self.validate(profile,x,sites)
                    x=copy.deepcopy(b);x['reference_build']=None
                    with self.assertRaises(ValueError):self.validate(profile,x,sites)

    def test_mixed_graph_qualification_requires_both_subjects_and_positive_assertions(self):
        profile='mixed-graph-synthetic'
        expected=[dict(file='graph.test.ts',line=l,title=t,expect_sites=1,condition=None,parameter_id=None,parameter_origin=None)
                  for l,t in [(100,'Synthetic red'),(110,'Synthetic zero native'),(120,'Synthetic green'),(130,'Synthetic zero reference')]]
        spec=dict(F.PROFILES[F.GP.NAME],sites={'graph':[100,110,120,130]},count=4,declarations=4,
                  manifest=F.Q.sha(F.canonical(sorted(expected,key=lambda x:(x['file'],x['title'])))))
        matchers={('graph.test.ts',r['line']):[{'matcher_start':[r['line']+1,5],'matcher_end':[r['line']+1,12]}] for r in expected}
        failures={'Synthetic red':'AssertionError: expected 0 to be 1\n at /tmp/runtime-fixture/native/__tests__/graph.test.ts:101:5'}
        subject={'member':self.member,'graph_probe_receipt':{'scope':F.GN.SCOPE,'probe_sha256':'6'*64,'archive_member':self.member,'stamp':self.stamp}}
        with patch.dict(F.PROFILES,{profile:spec}):
            b,s=self.fixture(profile,failures,expected,matchers,subject=subject,context_calls={
                ('native','Synthetic zero native'):0,('reference','Synthetic zero reference'):0})
            accepted,excluded=self.validate(profile,b,s,subject=subject)
            self.assertEqual(set(accepted),{('__tests__/graph.test.ts',100),('__tests__/graph.test.ts',120)})
            self.assertEqual(set(excluded),{('__tests__/graph.test.ts',110),('__tests__/graph.test.ts',130)})
            self.assertEqual(accepted['__tests__/graph.test.ts',100]['native_raw'],'failed')
            self.assertEqual(accepted['__tests__/graph.test.ts',120]['native_raw'],'passed')
            self.assertTrue(all(v['profile'].endswith('-runtime-archive-graph-probe') for v in accepted.values()))
            for fault in ('digest','report','copy-path','missing-copy','ref-copy','wrong-scope','foreign-member','wrong-audit'):
                x=copy.deepcopy(b)
                if fault=='digest':x['lanes'][1]['copied_graph_probe_sha256']='7'*64
                elif fault=='report':x['report']['graph_probe_sha256']='7'*64
                elif fault=='copy-path':x['lanes'][1]['copied_graph_probe_path']='/tmp/not-bound'
                elif fault=='missing-copy':del x['lanes'][1]['copied_graph_probe_sha256']
                elif fault=='ref-copy':x['lanes'][0]['copied_graph_probe_sha256']='6'*64
                elif fault=='wrong-scope':x['report']['scope']=F.CP.SCOPE
                elif fault=='foreign-member':x['member']=self.member
                elif fault=='wrong-audit':x['mixed_audit']={'synthetic':False}
                with self.subTest(fault=fault),self.assertRaises((ValueError,KeyError)):self.validate(profile,x,s,subject=subject)
            with self.assertRaises(ValueError):self.validate(profile,b,s,other={('__tests__/graph.test.ts',120):{}},subject=subject)

    def test_scip_inspection_distinct_subject_positive_counts_and_actual_raw_refusal(self):
        profile='scip-inspection-synthetic'
        expected=[dict(file='scip-adapter.test.ts',line=l,title=t,expect_sites=1,condition=None,parameter_id=None,parameter_origin=None)
                  for l,t in [(154,'Synthetic red'),(160,'Synthetic zero native'),(165,'Synthetic green'),(170,'Synthetic zero reference'),(218,'Synthetic strict conflict')]]
        spec=dict(F.PROFILES['scip-wire-inspection'],sites={'scip-adapter':[154,160,165,170,218]},count=5,declarations=5,
                  manifest=F.Q.sha(F.canonical(sorted(expected,key=lambda x:(x['file'],x['title'])))))
        matchers={('scip-adapter.test.ts',r['line']):[{'matcher_start':[r['line']+1,5],'matcher_end':[r['line']+1,12]}] for r in expected}
        failures={'Synthetic red':'AssertionError: expected 0 to be 1\n at /tmp/runtime-fixture/native/__tests__/scip-adapter.test.ts:155:5',
                  'Synthetic strict conflict':'Error: conflicting SCIP documents for b.ts\n at /tmp/runtime-fixture/native/__tests__/scip-adapter.test.ts:233:18'}
        subject={'member':self.member,'scip_probe_receipt':{'scope':F.SN.SCOPE,'probe_sha256':'6'*64,'archive_member':self.member,'stamp':self.stamp}}
        with patch.dict(F.PROFILES,{profile:spec}):
            b,s=self.fixture(profile,failures,expected,matchers,subject=subject,context_calls={
                ('native','Synthetic zero native'):0,('reference','Synthetic zero reference'):0,('native','Synthetic strict conflict'):0})
            accepted,excluded=self.validate(profile,b,s,subject=subject)
            self.assertEqual(set(accepted),{('__tests__/scip-adapter.test.ts',154),('__tests__/scip-adapter.test.ts',165)})
            self.assertEqual(set(excluded),{('__tests__/scip-adapter.test.ts',160),('__tests__/scip-adapter.test.ts',170),('__tests__/scip-adapter.test.ts',218)})
            self.assertEqual(accepted['__tests__/scip-adapter.test.ts',154]['native_raw'],'failed')
            self.assertEqual(accepted['__tests__/scip-adapter.test.ts',165]['native_raw'],'passed')
            strict=excluded['__tests__/scip-adapter.test.ts',218][0]
            self.assertEqual(strict['native_raw'],'failed')
            self.assertIn('strict conflicting-document refusal',strict['qualification_reason'])
            self.assertTrue(all(v['profile'].endswith('-runtime-archive-scip-probe') for v in accepted.values()))
            for fault in ('digest','report','copy-path','missing-copy','ref-copy','wrong-scope','foreign-member','wrong-audit','foreign-graph','fallback','nonlocal','overlap','foreign-env','wrong-count'):
                x=copy.deepcopy(b);ss=copy.deepcopy(s);other={}
                if fault=='digest':x['lanes'][1]['copied_scip_probe_sha256']='7'*64
                elif fault=='report':x['report']['scip_probe_sha256']='7'*64
                elif fault=='copy-path':x['lanes'][1]['copied_scip_probe_path']='/tmp/not-bound'
                elif fault=='missing-copy':del x['lanes'][1]['copied_scip_probe_sha256']
                elif fault=='ref-copy':x['lanes'][0]['copied_scip_probe_sha256']='6'*64
                elif fault=='wrong-scope':x['report']['scope']=F.GP.SCOPE
                elif fault=='foreign-member':x['member']=self.member
                elif fault=='wrong-audit':x['scip_audit']={'synthetic':False}
                elif fault=='foreign-graph':x['report']['graph_probe_sha256']='6'*64
                elif fault=='fallback':x['lanes'][1]['source_inventory']={'native_source_absent':False}
                elif fault=='nonlocal':ss['__tests__/scip-adapter.test.ts',154]['bucket']='mixed-provider-local'
                elif fault=='overlap':other={('__tests__/scip-adapter.test.ts',165):{}}
                elif fault=='foreign-env':x['lanes'][0]['scip_environment']['CODEWEAVE_SCIP_PROBE']='/tmp/foreign'
                elif fault=='wrong-count':x['lanes'][1]['raw'][F.SP.COUNT_NAME]=encoded(b'{"title":"unknown","calls":1}\n')
                with self.subTest(fault=fault),self.assertRaises((ValueError,KeyError)):self.validate(profile,x,ss,other,subject)
            # Even an unexpected raw green cannot qualify the deliberate strict contract.
            green,_=self.fixture(profile,{},expected,matchers,subject=subject)
            _,excluded=self.validate(profile,green,s,subject=subject)
            self.assertEqual(excluded['__tests__/scip-adapter.test.ts',218][0]['native_raw'],'passed')

    def test_context_raw_counts_retention_and_archive_role_are_independently_qualified(self):
        profile='context-synthetic'
        expected=[dict(file='context.test.ts',line=l,title=t,expect_sites=1,condition=None,parameter_id=None,parameter_origin=None)
                  for l,t in [(100,'Synthetic red'),(110,'Synthetic zero native'),(120,'Synthetic green'),(130,'Synthetic zero reference')]]
        spec=dict(F.PROFILES[F.CP.NAME],sites={'context':[100,110,120,130]},count=4,declarations=4,
                  manifest=F.Q.sha(F.canonical(sorted(expected,key=lambda r:(r['file'],r['title'])))))
        matchers={('context.test.ts',r['line']):[{'matcher_start':[r['line']+1,5],'matcher_end':[r['line']+1,12]}] for r in expected}
        failures={'Synthetic red':'AssertionError: expected 0 to be 1\n at /tmp/runtime-fixture/native/__tests__/context.test.ts:101:5'}
        with patch.dict(F.PROFILES,{profile:spec}):
            b,s=self.fixture(profile,failures,expected,matchers,context_calls={
                ('native','Synthetic zero native'):0,('reference','Synthetic zero reference'):0})
            accepted,excluded=self.validate(profile,b,s)
            self.assertEqual(set(accepted),{('__tests__/context.test.ts',100),('__tests__/context.test.ts',120)})
            self.assertEqual(set(excluded),{('__tests__/context.test.ts',110),('__tests__/context.test.ts',130)})
            self.assertEqual(accepted['__tests__/context.test.ts',100]['native_raw'],'failed')
            self.assertEqual(accepted['__tests__/context.test.ts',120]['native_raw'],'passed')
            for g in excluded.values():
                self.assertEqual(g[0]['qualification_reason'],'zero observed context assertion calls')
            for mode in ('retained-bundle','retained-report','retained-env','foreign-count-path','wrong-setup','missing-count','duplicate-count','wrong-count-type','forged-count-sha','report-count','source-fallback','wrong-audit','probe-subject','bad-owner','overlap'):
                x=copy.deepcopy(b);other=()
                raw=x['lanes'][1]['raw']
                if mode=='retained-bundle':x['context_retention']='retained'
                elif mode=='retained-report':x['report']['context_retention']='retained'
                elif mode=='retained-env':x['lanes'][1]['context_environment']['CONTEXT_RETAIN']='1'
                elif mode=='foreign-count-path':x['lanes'][1]['context_environment']['CONTEXT_ASSERTIONS']='/tmp/other.jsonl'
                elif mode=='wrong-setup':raw['assertions.mjs']=encoded(F.SETUP)
                elif mode=='missing-count':raw.pop(F.CP.COUNT_NAME)
                elif mode=='duplicate-count':
                    data=F.unblob(raw[F.CP.COUNT_NAME])
                    raw[F.CP.COUNT_NAME]=encoded(data+data.splitlines()[0]+b'\n')
                elif mode=='wrong-count-type':
                    data=F.unblob(raw[F.CP.COUNT_NAME]).replace(b'"calls":1',b'"calls":true',1)
                    raw[F.CP.COUNT_NAME]=encoded(data)
                elif mode=='forged-count-sha':raw[F.CP.COUNT_NAME]['sha256']='0'*64
                elif mode=='report-count':x['report']['cases'][0]['rust']['observed_assertion_calls']=0
                elif mode=='source-fallback':x['lanes'][1]['source_inventory']={'native_source_absent':False}
                elif mode=='wrong-audit':x['context_audit']={'synthetic':False}
                elif mode=='probe-subject':x['subject']={'scope':'candidate-library-probe','probe_sha256':'5'*64}
                elif mode=='bad-owner':x['lanes'][1]['ownership']['ownership_verified']=False
                else:other={next(iter(accepted))}
                with self.subTest(mode=mode),self.assertRaises((ValueError,KeyError)):
                    self.validate(profile,x,s,other)

    def test_library_probe_raw_red_noassert_and_subject_isolation(self):
        profile='extract-synthetic-test'
        e=[dict(file='extraction.test.ts',line=l,title=t,expect_sites=1,condition=None,parameter_id=None,parameter_origin=None) for l,t in [(100,'Synthetic red'),(110,'Synthetic noassert'),(120,'Synthetic green')]]
        spec=dict(F.PROFILES['extract-imports'],sites={'extraction':[100,110,120]},count=3,declarations=3,manifest=F.Q.sha(F.canonical(sorted(e,key=lambda r:(r['file'],r['title'])))))
        binding={'scope':'candidate-library-probe','probe_sha256':'6'*64,'stamp':self.stamp}
        matchers={('extraction.test.ts',r['line']):[{'matcher_start':[r['line']+1,5],'matcher_end':[r['line']+1,12]}] for r in e}
        fail={'Synthetic red':'AssertionError: expected 0 to be 1\n at /tmp/runtime-fixture/native/__tests__/extraction.test.ts:101:5','Synthetic noassert':'Error: no assertions found\n at /tmp/runtime-fixture/native/__tests__/extraction.test.ts:111:5'}
        with patch.dict(F.PROFILES,{profile:spec}):
            b,s=self.fixture(profile,fail,e,matchers,binding)
            accepted,excluded=self.validate(profile,b,s,subject=binding)
            self.assertEqual(len(accepted),2);self.assertEqual(len(excluded),1)
            self.assertEqual(accepted['__tests__/extraction.test.ts',100]['native_raw'],'failed')
            self.assertEqual(accepted['__tests__/extraction.test.ts',120]['native_raw'],'passed')
            self.assertTrue(all(v['profile'].endswith('-runtime-library-probe') for v in accepted.values()))
            for mode in ('archive-as-probe','double-subject','double-copy','double-report','wrong-copied-probe','transport','overlap','wrong-alias','source-fallback','wrong-audit','both-hashes'):
                x=copy.deepcopy(b);subject=binding;other=()
                if mode=='archive-as-probe':subject=self.member
                elif mode=='double-subject':x['member']=self.member
                elif mode=='double-copy':x['lanes'][1]['copied_member_sha256']=self.member['member_sha256']
                elif mode=='double-report':x['report']['binary_sha256']=self.member['member_sha256']
                elif mode=='wrong-copied-probe':x['lanes'][1]['copied_probe_sha256']='0'*64
                elif mode=='transport':
                    raw=x['lanes'][1]['raw'];r=json.loads(F.unblob(raw['result.json']));r['testResults'][0]['assertionResults'][0]['failureMessages']=['BROKEN_PORTABLE_ADAPTER_TRANSPORT: synthetic'];raw['result.json']=encoded(F.canonical(r))
                elif mode=='overlap':other={('__tests__/extraction.test.ts',100)}
                elif mode=='wrong-alias':
                    raw=x['lanes'][1]['raw'];cfg=json.loads(F.unblob(raw['vitest.config.mjs']).decode().removeprefix('export default '));cfg['resolve']['alias'].pop();raw['vitest.config.mjs']=encoded(b'export default '+F.canonical(cfg))
                elif mode=='source-fallback':x['lanes'][1]['source_inventory']={'native_source_absent':False}
                elif mode=='wrong-audit':x['extraction_audit']={'synthetic':False}
                else:subject=dict(binding,member_sha256=self.member['member_sha256']);x['subject']=subject
                with self.subTest(mode=mode),self.assertRaises((ValueError,KeyError)):
                    self.validate(profile,x,s,other,subject)

    def test_source_utility_raw_red_noassert_and_same_subject_scope(self):
        profile='utility-synthetic-test'
        e=[dict(file='strip-comments.test.ts',line=l,title=t,expect_sites=1,condition=None,parameter_id=None,parameter_origin=None) for l,t in [(13,'Synthetic red'),(20,'Synthetic noassert'),(31,'Synthetic green')]]
        spec=dict(F.PROFILES['source-comment-mask'],sites={'strip-comments':[13,20,31]},count=3,declarations=3,manifest=F.Q.sha(F.canonical(sorted(e,key=lambda r:(r['file'],r['title'])))))
        binding={'scope':'candidate-library-probe','probe_sha256':'6'*64,'stamp':self.stamp}
        matchers={('strip-comments.test.ts',r['line']):[{'matcher_start':[r['line']+1,5],'matcher_end':[r['line']+1,12]}] for r in e}
        fail={'Synthetic red':'AssertionError: expected 0 to be 1\n at /tmp/runtime-fixture/native/__tests__/strip-comments.test.ts:14:5','Synthetic noassert':'Error: no assertions found\n at /tmp/runtime-fixture/native/__tests__/strip-comments.test.ts:21:5'}
        with patch.dict(F.PROFILES,{profile:spec}):
            b,sites=self.fixture(profile,fail,e,matchers,binding)
            accepted,excluded=self.validate(profile,b,sites,subject=binding)
            self.assertEqual(len(accepted),2);self.assertEqual(len(excluded),1)
            self.assertEqual(accepted['__tests__/strip-comments.test.ts',13]['native_raw'],'failed')
            self.assertEqual(accepted['__tests__/strip-comments.test.ts',31]['native_raw'],'passed')
            self.assertTrue(all(v['profile'].endswith('-runtime-library-probe') for v in accepted.values()))
            for mode in ('wrong-audit','wrong-scope','wrong-source','wrong-role','source-fallback','wrong-alias','other-probe','overlap'):
                x=copy.deepcopy(b);subject=binding;other=()
                if mode=='wrong-audit':x['utility_audit']={'synthetic':False}
                elif mode=='wrong-scope':x['report']['scope']='candidate-library-probe (not packaged CLI)'
                elif mode=='wrong-source':x['report']['source_sha256']={}
                elif mode=='wrong-role':subject={'scope':'candidate-route-probe','probe_sha256':'6'*64,'stamp':self.stamp}
                elif mode=='source-fallback':x['lanes'][1]['source_inventory']={'native_source_absent':False}
                elif mode=='wrong-alias':
                    raw=x['lanes'][1]['raw'];cfg=json.loads(F.unblob(raw['vitest.config.mjs']).decode().removeprefix('export default '));cfg['resolve']['alias'].pop();raw['vitest.config.mjs']=encoded(b'export default '+F.canonical(cfg))
                elif mode=='other-probe':x['lanes'][1]['copied_probe_sha256']='0'*64
                else:other={('__tests__/strip-comments.test.ts',13)}
                with self.subTest(mode=mode),self.assertRaises((ValueError,KeyError)):
                    self.validate(profile,x,sites,other,subject)

    def test_preparse_utility_raw_red_noassert_and_same_subject_scope(self):
        profile='preparse-synthetic-test'
        e=[dict(file='extraction.test.ts',line=l,title=t,expect_sites=1,condition=None,parameter_id=None,parameter_origin=None) for l,t in [(13,'Synthetic red'),(20,'Synthetic noassert'),(31,'Synthetic green')]]
        spec=dict(F.PROFILES['c-preparse-utilities'],sites={'extraction':[13,20,31]},count=3,declarations=3,manifest=F.Q.sha(F.canonical(sorted(e,key=lambda r:(r['file'],r['title'])))))
        binding={'scope':'candidate-library-probe','probe_sha256':'6'*64,'stamp':self.stamp}
        matchers={('extraction.test.ts',r['line']):[{'matcher_start':[r['line']+1,5],'matcher_end':[r['line']+1,12]}] for r in e}
        fail={'Synthetic red':'AssertionError: expected 0 to be 1\n at /tmp/runtime-fixture/native/__tests__/extraction.test.ts:14:5','Synthetic noassert':'Error: no assertions found\n at /tmp/runtime-fixture/native/__tests__/extraction.test.ts:21:5'}
        with patch.dict(F.PROFILES,{profile:spec}):
            b,sites=self.fixture(profile,fail,e,matchers,binding)
            accepted,excluded=self.validate(profile,b,sites,subject=binding)
            self.assertEqual(len(accepted),2);self.assertEqual(len(excluded),1)
            self.assertEqual(accepted['__tests__/extraction.test.ts',13]['native_raw'],'failed')
            self.assertEqual(accepted['__tests__/extraction.test.ts',31]['native_raw'],'passed')
            self.assertTrue(all(v['profile'].endswith('-runtime-library-probe') for v in accepted.values()))
            for mode in ('wrong-audit','wrong-scope','wrong-source','wrong-role','source-fallback','wrong-alias','other-probe','overlap'):
                x=copy.deepcopy(b);subject=binding;other=()
                if mode=='wrong-audit':x['utility_audit']={'synthetic':False}
                elif mode=='wrong-scope':x['report']['scope']='candidate-library-probe (not packaged CLI)'
                elif mode=='wrong-source':x['report']['source_sha256']={}
                elif mode=='wrong-role':subject={'scope':'candidate-route-probe','probe_sha256':'6'*64,'stamp':self.stamp}
                elif mode=='source-fallback':x['lanes'][1]['source_inventory']={'native_source_absent':False}
                elif mode=='wrong-alias':
                    raw=x['lanes'][1]['raw'];cfg=json.loads(F.unblob(raw['vitest.config.mjs']).decode().removeprefix('export default '));cfg['resolve']['alias'].pop();raw['vitest.config.mjs']=encoded(b'export default '+F.canonical(cfg))
                elif mode=='other-probe':x['lanes'][1]['copied_probe_sha256']='0'*64
                else:other={('__tests__/extraction.test.ts',13)}
                with self.subTest(mode=mode),self.assertRaises((ValueError,KeyError)):
                    self.validate(profile,x,sites,other,subject)

    def test_core_query_raw_red_noassert_and_same_subject_scope(self):
        profile='core-query-synthetic-test'
        e=[dict(file='search-query-parser.test.ts',line=l,title=t,expect_sites=1,condition=None,parameter_id=None,parameter_origin=None) for l,t in [(13,'Synthetic red'),(20,'Synthetic noassert'),(31,'Synthetic green')]]
        spec=dict(F.PROFILES['query-grammar'],sites={'search-query-parser':[13,20,31]},count=3,declarations=3,manifest=F.Q.sha(F.canonical(sorted(e,key=lambda r:(r['file'],r['title'])))))
        binding={'scope':'candidate-core-query-probe','probe_sha256':'6'*64,'stamp':self.stamp}
        matchers={('search-query-parser.test.ts',r['line']):[{'matcher_start':[r['line']+1,5],'matcher_end':[r['line']+1,12]}] for r in e}
        fail={'Synthetic red':'AssertionError: expected 0 to be 1\n at /tmp/runtime-fixture/native/__tests__/search-query-parser.test.ts:14:5','Synthetic noassert':'Error: no assertions found\n at /tmp/runtime-fixture/native/__tests__/search-query-parser.test.ts:21:5'}
        with patch.dict(F.PROFILES,{profile:spec}):
            b,sites=self.fixture(profile,fail,e,matchers,binding)
            accepted,excluded=self.validate(profile,b,sites,subject=binding)
            self.assertEqual(len(accepted),2);self.assertEqual(len(excluded),1)
            self.assertEqual(accepted['__tests__/search-query-parser.test.ts',13]['native_raw'],'failed')
            self.assertEqual(accepted['__tests__/search-query-parser.test.ts',31]['native_raw'],'passed')
            self.assertTrue(all(v['profile'].endswith('-runtime-core-query-probe') for v in accepted.values()))
            for mode in ('wrong-audit','wrong-scope','wrong-source','wrong-role','source-fallback','wrong-alias','other-probe','overlap'):
                x=copy.deepcopy(b);subject=binding;other=()
                if mode=='wrong-audit':x['core_audit']={'synthetic':False}
                elif mode=='wrong-scope':x['report']['scope']='candidate-library-probe (not packaged CLI)'
                elif mode=='wrong-source':x['report']['source_sha256']={}
                elif mode=='wrong-role':subject={'scope':'candidate-route-probe','probe_sha256':'6'*64,'stamp':self.stamp}
                elif mode=='source-fallback':x['lanes'][1]['source_inventory']={'native_source_absent':False}
                elif mode=='wrong-alias':
                    raw=x['lanes'][1]['raw'];cfg=json.loads(F.unblob(raw['vitest.config.mjs']).decode().removeprefix('export default '));cfg['resolve']['alias'].pop();raw['vitest.config.mjs']=encoded(b'export default '+F.canonical(cfg))
                elif mode=='other-probe':x['lanes'][1]['copied_probe_sha256']='0'*64
                else:other={('__tests__/search-query-parser.test.ts',13)}
                with self.subTest(mode=mode),self.assertRaises((ValueError,KeyError)):
                    self.validate(profile,x,sites,other,subject)

    def test_exact_prompt_declarations_in_host_policy_file_keep_bucket_and_refuse_other_sites(self):
        # Historical receipt is used only for source identities. All outcomes
        # below are synthetic runtime-validator fixtures, never evidence.
        original=json.loads((F.V/'prompt_intent/original-observed.json').read_text())
        expected=[dict(F.Q.signature(r),condition=None,parameter_id=None,parameter_origin=None)
                  for r in original['cases'] if r['file']=='frontload-hook.test.ts']
        profile='prompt-intent-shapes'
        spec=F.PROFILES[profile]
        F.validate_manifest(profile,expected)
        binding={'scope':'candidate-core-query-probe','probe_sha256':'6'*64,'stamp':self.stamp}
        bundle,sites=self.fixture(profile,expected=expected,subject=binding)
        for site in sites.values():
            site['bucket']='host-or-policy'
            site['title']=site['full_title']
        accepted,excluded=self.validate(profile,bundle,sites,subject=binding)
        self.assertEqual(len(accepted),22)
        self.assertEqual(set(accepted),set(sites))
        self.assertFalse(excluded)
        self.assertTrue(all(v['native_raw']=='passed' for v in accepted.values()))
        import full_local_parity as P
        self.assertTrue(all(s['bucket']=='host-or-policy' for s in P.report(sites,accepted)['sites']))

        key=('__tests__/frontload-hook.test.ts',141)
        site=sites[key]
        self.assertTrue(F.eligible_census_declaration(profile,spec,key,site))
        self.assertTrue(F.eligible_census_declaration('query-grammar',F.PROFILES['query-grammar'],
                                                     key,dict(site,bucket='local-primary')))
        for wrong_profile,wrong_spec,wrong_key,wrong_site in (
            ('query-grammar',spec,key,site),
            ('foreign-prompt-profile',spec,key,site),
            (profile,dict(spec,manifest='0'*64),key,site),
            (profile,dict(spec,sources={'frontload-hook':'0'*64}),key,site),
            (profile,dict(spec,subject='archive-cli'),key,site),
            (profile,dict(spec,sites={'frontload-hook':[43,141]}),key,site),
            (profile,spec,('__tests__/frontload-hook.test.ts',43),dict(site,line=43)),
            (profile,spec,('__tests__/segment-vocab.test.ts',141),site),
            (profile,spec,('__tests__/frontload-hook.test.ts','141'),site),
            (profile,spec,key,dict(site,bucket='provider-operation')),
            (profile,spec,key,dict(site,bucket='unknown')),
            (profile,spec,key,dict(site,source_sha256='0'*64)),
            (profile,spec,key,dict(site,line=149)),
            (profile,spec,key,dict(site,dynamic=True)),
            (profile,spec,key,dict(site,full_title='')),
            (profile,spec,key,None),
        ):
            with self.subTest(profile=wrong_profile,key=wrong_key,site=wrong_site):
                self.assertFalse(F.eligible_census_declaration(wrong_profile,wrong_spec,wrong_key,wrong_site))
        for mode in ('provider','wrong-source','unknown','ambiguous','wrong-title','overlap'):
            changed=copy.deepcopy(sites);other=()
            if mode=='provider':changed[key]['bucket']='provider-operation'
            elif mode=='wrong-source':changed[key]['source_sha256']='0'*64
            elif mode=='unknown':del changed[key]
            elif mode=='ambiguous':changed[key]['dynamic']=True
            elif mode=='wrong-title':changed[key]['full_title']='Wrong title'
            else:other={key}
            with self.subTest(mode=mode),self.assertRaises(ValueError):
                self.validate(profile,bundle,changed,other,subject=binding)

        general_profile='core-query-host-test'
        generic=[dict(file='search-query-parser.test.ts',line=19,title='Synthetic body',expect_sites=1,
                      condition=None,parameter_id=None,parameter_origin=None)]
        generic_spec=dict(F.PROFILES['query-grammar'],sites={'search-query-parser':[19]},count=1,
                          declarations=1,manifest=F.Q.sha(F.canonical(generic)))
        with patch.dict(F.PROFILES,{general_profile:generic_spec}):
            ordinary,ordinary_sites=self.fixture(general_profile,expected=generic,subject=binding)
            self.assertEqual(len(self.validate(general_profile,ordinary,ordinary_sites,subject=binding)[0]),1)
            ordinary_sites['__tests__/search-query-parser.test.ts',19]['bucket']='host-or-policy'
            with self.assertRaisesRegex(ValueError,'unknown/provider/overlapping declaration'):
                self.validate(general_profile,ordinary,ordinary_sites,subject=binding)

    def test_import_catalog_new_subject_requires_local_primary_and_real_matchers(self):
        profile='import-catalog-synthetic-test'
        e=[dict(file='resolution.test.ts',line=l,title=t,expect_sites=1,condition=None,parameter_id=None,parameter_origin=None) for l,t in [(534,'Synthetic red'),(556,'Synthetic green'),(578,'Synthetic noassert')]]
        spec=dict(F.PROFILES['explicit-import-catalog'],sites={'resolution':[534,556,578]},count=3,declarations=3,manifest=F.Q.sha(F.canonical(sorted(e,key=lambda r:(r['file'],r['title'])))))
        binding={'scope':'candidate-import-catalog-probe','probe_sha256':'6'*64,'stamp':self.stamp}
        matchers={('resolution.test.ts',r['line']):[{'matcher_start':[r['line']+1,5],'matcher_end':[r['line']+1,12]}] for r in e}
        failure={'Synthetic red':'AssertionError: expected 0 to be 1\n at /tmp/runtime-fixture/native/__tests__/resolution.test.ts:535:5','Synthetic noassert':'Error: no assertions found\n at /tmp/runtime-fixture/native/__tests__/resolution.test.ts:579:5'}
        with patch.dict(F.PROFILES,{profile:spec}):
            b,sites=self.fixture(profile,failure,e,matchers,binding)
            accepted,excluded=self.validate(profile,b,sites,subject=binding)
            self.assertEqual(len(accepted),2);self.assertEqual(len(excluded),1)
            self.assertEqual(accepted['__tests__/resolution.test.ts',534]['native_raw'],'failed')
            self.assertTrue(all(v['profile'].endswith('-runtime-import-catalog-probe') for v in accepted.values()))
            for mode in ('wrong-audit','wrong-scope','wrong-source','wrong-role','source-fallback','overlap','host-bucket'):
                x=copy.deepcopy(b);subject=binding;other=();ss=copy.deepcopy(sites)
                if mode=='wrong-audit':x['import_catalog_audit']={'synthetic':False}
                elif mode=='wrong-scope':x['report']['scope']='candidate-route-probe (not packaged CLI or extraction probe)'
                elif mode=='wrong-source':x['report']['source_sha256']={}
                elif mode=='wrong-role':subject={'scope':'candidate-route-probe','probe_sha256':'6'*64,'stamp':self.stamp}
                elif mode=='source-fallback':x['lanes'][1]['source_inventory']={'native_source_absent':False}
                elif mode=='host-bucket':ss['__tests__/resolution.test.ts',534]['bucket']='host-or-policy'
                else:other={('__tests__/resolution.test.ts',534)}
                with self.subTest(mode=mode),self.assertRaises((ValueError,KeyError)):
                    self.validate(profile,x,ss,other,subject)

    def test_route_probe_raw_red_and_role_custody(self):
        profile='routes-synthetic-test'
        e=[dict(file='frameworks.test.ts',line=l,title=t,expect_sites=1,condition=None,parameter_id=None,parameter_origin=None) for l,t in [(52,'Synthetic red'),(71,'Synthetic green')]]
        spec=dict(F.PROFILES['routes-python-js'],sites={'frameworks':[52,71]},count=2,declarations=2,manifest=F.Q.sha(F.canonical(sorted(e,key=lambda r:(r['file'],r['title'])))))
        binding={'scope':'candidate-route-probe','probe_sha256':'6'*64,'stamp':self.stamp}
        matchers={('frameworks.test.ts',r['line']):[{'matcher_start':[r['line']+1,5],'matcher_end':[r['line']+1,12]}] for r in e}
        failure={'Synthetic red':'AssertionError: expected 0 to be 1\n at /tmp/runtime-fixture/native/__tests__/frameworks.test.ts:53:5'}
        with patch.dict(F.PROFILES,{profile:spec}):
            b,sites=self.fixture(profile,failure,e,matchers,binding)
            accepted,excluded=self.validate(profile,b,sites,subject=binding)
            self.assertEqual(len(accepted),2);self.assertEqual(len(excluded),0)
            self.assertEqual(accepted['__tests__/frameworks.test.ts',52]['native_raw'],'failed')
            self.assertTrue(all(v['profile'].endswith('-runtime-route-probe') for v in accepted.values()))
            for mode in ('wrong-audit','wrong-scope','wrong-source','source-fallback','double-subject','wrong-alias','other-probe'):
                x=copy.deepcopy(b);subject=binding
                if mode=='wrong-audit':x['route_audit']={'synthetic':False}
                elif mode=='wrong-scope':x['report']['scope']='candidate-library-probe (not packaged CLI)'
                elif mode=='wrong-source':x['report']['source_sha256']={}
                elif mode=='source-fallback':x['lanes'][1]['source_inventory']={'native_source_absent':False}
                elif mode=='double-subject':x['member']=self.member
                elif mode=='other-probe':subject=dict(binding,scope='candidate-library-probe');x['subject']=subject
                else:
                    raw=x['lanes'][1]['raw'];cfg=json.loads(F.unblob(raw['vitest.config.mjs']).decode().removeprefix('export default '));cfg['resolve']['alias'].pop();raw['vitest.config.mjs']=encoded(b'export default '+F.canonical(cfg))
                with self.subTest(mode=mode),self.assertRaises((ValueError,KeyError)):
                    self.validate(profile,x,sites,subject=subject)

    def test_graph_archive_raw_boundary_no_probe_credit(self):
        profile='graph-synthetic-test'
        e=[dict(file='resolution.test.ts',line=l,title=t,expect_sites=1,condition=None,parameter_id=None,parameter_origin=None) for l,t in [(916,'Synthetic red'),(962,'Synthetic unsupported'),(992,'Synthetic green')]]
        spec=dict(F.PROFILES['graph-resolution-integration'],sites={'resolution':[916,962,992]},count=3,declarations=3,manifest=F.Q.sha(F.canonical(sorted(e,key=lambda r:(r['file'],r['title'])))))
        matchers={('resolution.test.ts',r['line']):[{'matcher_start':[r['line']+1,5],'matcher_end':[r['line']+1,12]}] for r in e}
        failure={'Synthetic red':'AssertionError: expected 0 to be 1\n at /tmp/runtime-fixture/native/__tests__/resolution.test.ts:917:5','Synthetic unsupported':'Error: UNQUALIFIED_SECOND_RESOLUTION_STATS'}
        with patch.dict(F.PROFILES,{profile:spec}):
            b,s=self.fixture(profile,failure,e,matchers)
            accepted,excluded=self.validate(profile,b,s)
            self.assertEqual(len(accepted),2);self.assertEqual(len(excluded),1)
            self.assertEqual(accepted['__tests__/resolution.test.ts',916]['native_raw'],'failed')
            self.assertIn('second resolution pass',excluded['__tests__/resolution.test.ts',962][0]['qualification_reason'])
            self.assertTrue(all(v['profile'].endswith('-runtime-archive') for v in accepted.values()))
            wrong,s=self.fixture(profile,{'Synthetic red':'Error: UNQUALIFIED_SECOND_RESOLUTION_STATS'},e,matchers)
            with self.assertRaises(ValueError):self.validate(profile,wrong,s)

            for mode in ('wrong-audit','wrong-scope','wrong-source','source-fallback','double-subject','wrong-alias'):
                x=copy.deepcopy(b)
                if mode=='wrong-audit':x['graph_audit']={'synthetic':False}
                elif mode=='wrong-scope':x['report']['scope']='candidate-library-probe (not packaged CLI)'
                elif mode=='wrong-source':x['report']['source_sha256']={}
                elif mode=='source-fallback':x['lanes'][1]['source_inventory']={'native_source_absent':False}
                elif mode=='double-subject':x['subject']={'probe_sha256':'5'*64}
                else:
                    raw=x['lanes'][1]['raw'];cfg=json.loads(F.unblob(raw['vitest.config.mjs']).decode().removeprefix('export default '));cfg['resolve']['alias'].pop();raw['vitest.config.mjs']=encoded(b'export default '+F.canonical(cfg))
                with self.subTest(mode=mode),self.assertRaises((ValueError,KeyError)):
                    self.validate(profile,x,s)

    def test_framework_archive_raw_boundary_no_probe_credit(self):
        profile='framework-archive-synthetic-test'
        e=[dict(file='cfml-inheritance-resolution.test.ts',line=l,title=t,expect_sites=1,condition=None,parameter_id=None,parameter_origin=None) for l,t in [(61,'Synthetic red'),(68,'Synthetic noassert'),(77,'Synthetic green')]]
        spec=dict(F.PROFILES['cfml-inheritance-graph'],sites={'cfml-inheritance-resolution':[61,68,77]},count=3,declarations=3,manifest=F.Q.sha(F.canonical(sorted(e,key=lambda r:(r['file'],r['title'])))))
        matchers={('cfml-inheritance-resolution.test.ts',r['line']):[{'matcher_start':[r['line']+1,5],'matcher_end':[r['line']+1,12]}] for r in e}
        failure={'Synthetic red':'AssertionError: expected 0 to be 1\n at /tmp/runtime-fixture/native/__tests__/cfml-inheritance-resolution.test.ts:62:5','Synthetic noassert':'Error: no assertions found\n at /tmp/runtime-fixture/native/__tests__/cfml-inheritance-resolution.test.ts:69:5'}
        with patch.dict(F.PROFILES,{profile:spec}):
            b,s=self.fixture(profile,failure,e,matchers)
            accepted,excluded=self.validate(profile,b,s)
            self.assertEqual(len(accepted),2);self.assertEqual(len(excluded),1)
            self.assertEqual(accepted['__tests__/cfml-inheritance-resolution.test.ts',61]['native_raw'],'failed')
            self.assertIn(('__tests__/cfml-inheritance-resolution.test.ts',68),excluded)
            self.assertTrue(all(v['profile'].endswith('-runtime-archive') for v in accepted.values()))
            wrong,s=self.fixture(profile,{'Synthetic red':'Error: UNQUALIFIED_SECOND_RESOLUTION_STATS'},e,matchers)
            with self.assertRaises(ValueError):self.validate(profile,wrong,s)

            for mode in ('wrong-audit','wrong-scope','wrong-source','source-fallback','double-subject','wrong-alias'):
                x=copy.deepcopy(b)
                if mode=='wrong-audit':x['graph_audit']={'synthetic':False}
                elif mode=='wrong-scope':x['report']['scope']='candidate-library-probe (not packaged CLI)'
                elif mode=='wrong-source':x['report']['source_sha256']={}
                elif mode=='source-fallback':x['lanes'][1]['source_inventory']={'native_source_absent':False}
                elif mode=='double-subject':x['subject']={'probe_sha256':'5'*64}
                else:
                    raw=x['lanes'][1]['raw'];cfg=json.loads(F.unblob(raw['vitest.config.mjs']).decode().removeprefix('export default '));cfg['resolve']['alias'].pop();raw['vitest.config.mjs']=encoded(b'export default '+F.canonical(cfg))
                with self.subTest(mode=mode),self.assertRaises((ValueError,KeyError)):
                    self.validate(profile,x,s)

    def test_synthesis_archive_raw_boundary_no_probe_credit(self):
        profile='synthesis-archive-synthetic-test'
        e=[dict(file='arkts-resolution.test.ts',line=l,title=t,expect_sites=1,condition=None,parameter_id=None,parameter_origin=None) for l,t in [(61,'Synthetic red'),(68,'Synthetic noassert'),(77,'Synthetic green')]]
        spec=dict(F.PROFILES['synthesis-arkts-graph'],sites={'arkts-resolution':[61,68,77]},count=3,declarations=3,manifest=F.Q.sha(F.canonical(sorted(e,key=lambda r:(r['file'],r['title'])))))
        matchers={('arkts-resolution.test.ts',r['line']):[{'matcher_start':[r['line']+1,5],'matcher_end':[r['line']+1,12]}] for r in e}
        failure={'Synthetic red':'AssertionError: expected 0 to be 1\n at /tmp/runtime-fixture/native/__tests__/arkts-resolution.test.ts:62:5','Synthetic noassert':'Error: no assertions found\n at /tmp/runtime-fixture/native/__tests__/arkts-resolution.test.ts:69:5'}
        with patch.dict(F.PROFILES,{profile:spec}):
            b,s=self.fixture(profile,failure,e,matchers)
            accepted,excluded=self.validate(profile,b,s)
            self.assertEqual(len(accepted),2);self.assertEqual(len(excluded),1)
            self.assertEqual(accepted['__tests__/arkts-resolution.test.ts',61]['native_raw'],'failed')
            self.assertIn(('__tests__/arkts-resolution.test.ts',68),excluded)
            self.assertTrue(all(v['profile'].endswith('-runtime-archive') for v in accepted.values()))
            wrong,s=self.fixture(profile,{'Synthetic red':'Error: UNQUALIFIED_SECOND_RESOLUTION_STATS'},e,matchers)
            with self.assertRaises(ValueError):self.validate(profile,wrong,s)

            for mode in ('wrong-audit','wrong-scope','wrong-source','source-fallback','double-subject','wrong-alias'):
                x=copy.deepcopy(b)
                if mode=='wrong-audit':x['graph_audit']={'synthetic':False}
                elif mode=='wrong-scope':x['report']['scope']='candidate-library-probe (not packaged CLI)'
                elif mode=='wrong-source':x['report']['source_sha256']={}
                elif mode=='source-fallback':x['lanes'][1]['source_inventory']={'native_source_absent':False}
                elif mode=='double-subject':x['subject']={'probe_sha256':'5'*64}
                else:
                    raw=x['lanes'][1]['raw'];cfg=json.loads(F.unblob(raw['vitest.config.mjs']).decode().removeprefix('export default '));cfg['resolve']['alias'].pop();raw['vitest.config.mjs']=encoded(b'export default '+F.canonical(cfg))
                with self.subTest(mode=mode),self.assertRaises((ValueError,KeyError)):
                    self.validate(profile,x,s)

    def test_exact_receiver_expansion_and_raw_red(self):
        title=self.receiver['cases'][0]['title'];failure='AssertionError: expected 0 to be greater than 0\n    at /tmp/runtime-fixture/native/__tests__/resolution.test.ts:1985:11'
        b,s=self.fixture('receiver',{title:failure});paired,excluded=self.validate('receiver',b,s)
        self.assertEqual(len(paired),9);self.assertEqual(sum(len(x['invocations'])for x in paired.values()),29);self.assertFalse(excluded)
        self.assertEqual(paired['__tests__/resolution.test.ts',1970]['native_raw'],'failed')

    def test_preassertion_refusal_and_noassert_do_not_count(self):
        title=self.value['cases'][0]['title'];b,s=self.fixture('value',{title:'Error: NativeExtractionRefused: snapshot unchanged on error'})
        paired,excluded=self.validate('value',b,s);self.assertEqual((len(paired),len(excluded)),(48,1));self.assertEqual(next(iter(excluded.values()))[0]['native_outcome']['phase'],'native_extraction_refused')
        title=self.receiver['cases'][0]['title'];b,s=self.fixture('receiver',{title:'AssertionError: expected any number of assertions, but got none'})
        paired,excluded=self.validate('receiver',b,s);self.assertEqual((len(paired),len(excluded)),(8,1));self.assertEqual(len(next(iter(excluded.values()))),17)

    def test_unattributed_and_outside_body_errors_not_counted(self):
        for profile in ('receiver','value'):
            title=(self.receiver if profile=='receiver' else self.value)['cases'][0]['title']
            for message in ('AssertionError: adapter failure', 'AssertionError: mismatch\n at /tmp/runtime-fixture/native/__tests__/resolution.test.ts:1:1', 'AssertionError: adapter at setup\n at /tmp/runtime-fixture/native/__tests__/resolution.test.ts:1972:11', 'AssertionError: wrong checkout\n at /tmp/other/native/__tests__/resolution.test.ts:1985:11'):
                b,s=self.fixture(profile,{title:message});paired,excluded=self.validate(profile,b,s);self.assertEqual(len(excluded),1)

    def test_cohort_rejection_does_not_stop_later_cohort(self):
        original={('prior',1):{'native_raw':'passed'}};extra={('later',2):{'native_raw':'failed'}}
        with patch.object(F,'PROFILES',{name:F.PROFILES[name] for name in ('receiver','value')}),patch.object(F,'measure',side_effect=[RuntimeError('guard failed'),{'status':'complete'}]),patch.object(F,'validate',side_effect=[ValueError('first rejected'),(extra,{})]) as validate:
            observed,bundles=F.collect(self.up,self.exe,self.member,self.stamp,{},original)
        self.assertEqual(observed,original|extra);self.assertEqual(original,{('prior',1):{'native_raw':'passed'}})
        self.assertEqual(bundles['receiver']['qualification_error'],'first rejected');self.assertEqual(bundles['value']['status'],'complete');self.assertEqual(validate.call_count,2)

    def test_project_policy_exact_literal_manifest_and_cache_boundary(self):
        title=self.policy['cases'][0]['title']
        failure='AssertionError: expected a to be b\n at /tmp/runtime-fixture/native/__tests__/include-config.test.ts:58:38'
        b,s=self.fixture('project_policy',{title:failure});paired,excluded=self.validate('project_policy',b,s)
        self.assertEqual((len(paired),len(excluded)),(21,3))
        self.assertEqual(paired['__tests__/include-config.test.ts',57]['native_raw'],'failed')
        self.assertTrue(all(g[0]['native_raw']=='passed' and 'mtime-cache contract' in g[0]['qualification_reason'] for g in excluded.values()))
        wrong_title='AssertionError: adapter setup\n at /tmp/runtime-fixture/native/__tests__/include-config.test.ts:57:4'
        b,s=self.fixture('project_policy',{title:wrong_title});paired,excluded=self.validate('project_policy',b,s)
        self.assertEqual((len(paired),len(excluded)),(20,4))
        for mode in ('condition','pattern','aliases','order'):
            x=copy.deepcopy(b)
            if mode=='condition':x['expected'][0]['condition']='posix'
            elif mode=='pattern':x['lanes'][1]['argv'][x['lanes'][1]['argv'].index('--testNamePattern')+1]='.*'
            elif mode=='aliases':
                raw=x['lanes'][1]['raw'];cfg=json.loads(F.unblob(raw['vitest.config.mjs']).decode().removeprefix('export default '));cfg['resolve']['alias']=[];raw['vitest.config.mjs']=encoded(b'export default '+F.canonical(cfg))
            else:x['expected'].reverse()
            with self.subTest(mode=mode),self.assertRaises(ValueError):self.validate('project_policy',x,s)

    def test_project_config_exact_direct_launcher_and_fresh_reference(self):
        title=next(r['title'] for r in self.config['cases'] if r['file']=='index-command.test.ts' and r['line']==82)
        failure='AssertionError: expected a to be b\n at /tmp/runtime-fixture/native/__tests__/index-command.test.ts:97:17'
        b,s=self.fixture('project_config',{title:failure});paired,excluded=self.validate('project_config',b,s)
        self.assertEqual((len(paired),len(excluded)),(19,1))
        self.assertEqual(paired['__tests__/index-command.test.ts',82]['native_raw'],'failed')
        self.assertIn(('__tests__/include-ignored-config.test.ts',78),excluded)
        for mode in ('receipt','reference_link','reference_launcher','raw_launcher','raw_package','raw_native_package','driver','pattern'):
            x=copy.deepcopy(b)
            if mode=='receipt':x['reference_build']=None
            elif mode=='reference_link':x['lanes'][0]['project_config_fixture']['reference_dist_link']='/tmp/wrong/dist'
            elif mode=='reference_launcher':x['report']['reference_launcher_sha256']='0'*64
            elif mode=='raw_launcher':x['lanes'][1]['raw']['fixture.launcher.cjs']=encoded(b'wrong')
            elif mode=='raw_package':x['lanes'][0]['raw']['fixture.package.json']=encoded(b'wrong')
            elif mode=='raw_native_package':x['lanes'][1]['raw']['fixture.launcher.package.json']=encoded(b'wrong')
            elif mode=='driver':x['lanes'][1]['copied_driver_sha256']['dist/bin/codegraph.js']='0'*64
            else:x['lanes'][1]['argv'][x['lanes'][1]['argv'].index('--testNamePattern')+1]='.*'
            with self.subTest(mode=mode),self.assertRaises(ValueError):self.validate('project_config',x,s)

    def test_stale_tampered_and_overlapping_rejected(self):
        b,s=self.fixture('receiver')
        for mode in ('stamp','member','fence','source','parameter','missing','duplicate','raw_hash','raw_result','owner','setup','phase','report','driver','bucket','root','pattern','config_path','alias','suite_path','overlap'):
            with self.subTest(mode=mode):
                x=copy.deepcopy(b);ss=copy.deepcopy(s);other=()
                if mode=='stamp':x['stamp']['run_attempt']='4'
                elif mode=='member':x['member']['member_sha256']='0'*64
                elif mode=='fence':x['input_after']='0'*64
                elif mode=='source':ss[next(iter(ss))]['source_sha256']='0'*64
                elif mode=='parameter':x['expected'][0]['parameter_origin']['index']+=1
                elif mode=='missing':x['report']['cases'].pop()
                elif mode=='duplicate':x['expected'][-1]=x['expected'][0]
                elif mode=='raw_hash':x['lanes'][0]['raw']['result.json']['sha256']='0'*64
                elif mode=='raw_result':x['lanes'][0]['raw']['result.json']=encoded(b'{}')
                elif mode=='owner':x['lanes'][1]['ownership']['adopted']=[{'pid':3}]
                elif mode=='setup':x['lanes'][0]['raw']['assertions.mjs']=encoded(b'')
                elif mode=='phase':x['report']['cases'][0]['rust']['phase']='native_index_refused_before_assertions'
                elif mode=='report':x['report']['cases'][0]['reference']['status']='failed'
                elif mode=='driver':x['lanes'][1]['copied_driver_sha256']['adapter.mjs']='0'*64
                elif mode=='bucket':ss[next(iter(ss))]['bucket']='provider-operation'
                elif mode=='root':x['lanes'][1]['cwd']='/tmp/wrong/native'
                elif mode=='pattern':x['lanes'][1]['argv'][x['lanes'][1]['argv'].index('--testNamePattern')+1]='.*'
                elif mode=='config_path':x['lanes'][1]['argv'][x['lanes'][1]['argv'].index('--config')+1]='/tmp/other/config'
                elif mode=='alias':
                    raw=x['lanes'][1]['raw'];cfg=json.loads(F.unblob(raw['vitest.config.mjs']).decode().removeprefix('export default '));cfg['resolve']['alias']=[];raw['vitest.config.mjs']=encoded(b'export default '+F.canonical(cfg))
                elif mode=='suite_path':
                    raw=x['lanes'][1]['raw'];report=json.loads(F.unblob(raw['result.json']));report['testResults'][0]['name']='/tmp/wrong/native/__tests__/resolution.test.ts';raw['result.json']=encoded(F.canonical(report))
                else:other={next(iter(ss))}
                with self.assertRaises((ValueError,KeyError)):self.validate('receiver',x,ss,other)
