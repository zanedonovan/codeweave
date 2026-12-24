#!/usr/bin/env python3
"""Replay 48 exact original declaration and indexing tests using real extraction, index and query surfaces."""
import argparse, hashlib, importlib.util, json, os, re, shlex, subprocess, tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
R=H.parents[1]
spec=importlib.util.spec_from_file_location('extract_lane',H.parent/'extraction_bodies/run_extraction.py')
X=importlib.util.module_from_spec(spec);spec.loader.exec_module(X)
groups={'ArkTS Extraction':16, 'Scala Extraction':22, 'Scala cross-file dependencies':1, 'Default import resolution (renamed default export)':1, 'Full Indexing':8}
SELECTED_FIRST_PRIOR_SHA256='8969d86ba9f0090a3a18b084a0e8c90b199bb1f5f4ae5f03a5dcbc247ab205ed'
SELECTED_FIRST_PRIOR_RUNNER_SHA256='ab1d8103db44619ab56e8a923a56191c7a4653d11f9aacc61bc2521599bcd334'

def selected_first_prior(cases,pin):
    p=H.parent/'quality/c027f35/p17-declarations.json'
    assert X.digest(p)==SELECTED_FIRST_PRIOR_SHA256
    prior=json.loads(p.read_bytes())
    assert prior['upstream']==X.PIN and prior['suite_sha256']==hashlib.sha256(pin['extraction']).hexdigest()
    assert prior['reference_pass']==48 and prior['native_pass']==46
    identity=lambda r:(r['file'],r['title'],r['line'],r['expect_sites'])
    assert len(prior['cases'])==len(cases)==48 and [identity(r) for r in prior['cases']]==[identity(r) for r in cases]
    assert all(r['reference']['status']=='passed' for r in prior['cases'])
    failed=[r for r in prior['cases'] if r['rust']['status']!='passed']
    assert {r['line'] for r in failed}=={6806,6837} and len(failed)==2 and all(r['expect_sites']==4 and r['phase']=='fresh_selective_unavailable' and r['rust']=={'status':'failed','failure':'Error: SourceScope: selective sync requires existing publication'} for r in failed)
    # The only changed harness source in this mode is this expectation driver.
    # Original adapters, support modules, selector and native probe sources
    # must keep their exact prior bytes. Actual current binaries are separate.
    for path,digest in prior['harness_sha256'].items():
        if path=='verification/declaration_index/run.py':
            assert digest==SELECTED_FIRST_PRIOR_RUNNER_SHA256
        else:
            assert X.digest(R/path)==digest,path
    return prior

def run(up,cli,source,query,baseline=False,selected_first=False):
    assert not (baseline and selected_first)
    pin=X.pinned_tests(up,X.PIN,['extraction'])
    selector=H.parent/'extended_bodies/select.cjs'
    cases=json.loads(subprocess.check_output(['node',selector,up],input=json.dumps({'extraction.test.ts':{'source':pin['extraction'].decode(),'groups':list(groups)}}).encode()))
    keys={(r['file'],r['title']) for r in cases}
    assert len(keys)==len(cases)==sum(groups.values())==48 and all(sum(r['title'].startswith(g+' ')for r in cases)==n for g,n in groups.items())
    prior=selected_first_prior(cases,pin) if selected_first else None
    selected_inputs={k:X.digest(v) for k,v in (('cli',cli),('source',source),('graph',query))} if selected_first else None
    inventory=json.loads((H.parent/'quality/14659ce/vitest-inventory.json').read_bytes())['files']['__tests__/extraction.test.ts']['cases']
    byline={c['line']:c.get('evidence',{})for c in inventory}
    assert all(set(byline[r['line']])<={'raw_parse','specialist_parse'} for r in cases) and sum(not byline[r['line']] for r in cases)==28
    modules={'dialects.mjs':H.parent/'native_dialects/adapter.mjs','source-core.mjs':X.HERE/'adapter.mjs','c-rules.mjs':H.parent/'c_family_rules/adapter.mjs','graph-query.mjs':H.parent/'graph_bodies/adapter.mjs',
             'old-graph.mjs':H.parent/'extended_bodies/graph-adapter.mjs','cli-core.mjs':H.parent/'portable_bodies/adapter.mjs'}
    opts=dict(adapter_path=H/'adapter.mjs',support_modules=modules,expected_count=48,pattern='^(?:'+'|'.join(map(re.escape,groups))+') ',require_assertions=True,alias_names=X.ALIASES)
    with tempfile.TemporaryDirectory() as work:
        w=Path(work);transport=w/'native-launch';transport.write_text('#!/bin/sh\nif [ "$#" -eq 0 ]; then exec '+shlex.quote(str(source))+'; fi\nexec '+shlex.quote(str(cli))+' "$@"\n');transport.chmod(0o700)
        os.environ['CODEWEAVE_GRAPH_PROBE']=str(query)
        a=X.lane(w,up,transport,False,pin,**opts);b=X.lane(w,up,transport,True,pin,**opts)
    assert a.keys()==b.keys()==keys and pin==X.pinned_tests(up,X.PIN,['extraction'])
    if selected_first:
        assert selected_first_prior(cases,pin)==prior and selected_inputs=={k:X.digest(v) for k,v in (('cli',cli),('source',source),('graph',query))}
    rows=[]
    for r in cases:
        k=r['file'],r['title']
        z=b[k]
        if not selected_first:
            assert a[k]['status']=='passed'
            assert z['status']=='passed' or z.get('failure','').startswith(('AssertionError:','Error: SourceScope:', 'Error: NativeExtractionError:','NativeExtractionError:')) or baseline and z.get('failure','').startswith('Error: Missing frozen SDK operation'),(k,z)
        rows.append(dict(**r,level='published project' if r['line'] in (5330,6122,6668,6704,6732,6757,6791,6806,6823,6837) else 'raw source API',prior=list(byline[r['line']]),phase='body_asserted' if z['status']=='passed' else 'fresh_selective_unavailable' if 'SourceScope:' in z.get('failure','') else 'missing_sdk' if 'Missing frozen SDK' in z.get('failure','') else 'parse_refused' if 'NativeExtractionError:' in z.get('failure','') else 'body_assertion_failed',reference=a[k],rust=z))
    failed={r['line']:r['phase'] for r in rows if r['rust']['status']!='passed'}
    expected={6806:'fresh_selective_unavailable',6837:'fresh_selective_unavailable'}
    if baseline:expected[5330]='body_assertion_failed'
    if not selected_first:assert failed==expected,(failed,expected)
    paths=[Path(__file__),H/'adapter.mjs',selector,Path(X.__file__),H.parent/'portable_bodies/run.py',*modules.values(),R/'crates/extract/examples/c_family_probe.rs',R/'crates/core/examples/graph_query_probe.rs']
    result=dict(upstream=X.PIN,scope='38 native language and ten actual indexing bodies; selected sync errors are not fresh selective index success. No rewrites of original assertions.',reference_pass=sum(r['reference']['status']=='passed'for r in rows),native_pass=sum(r['rust']['status']=='passed'for r in rows),
                suite_sha256=hashlib.sha256(pin['extraction']).hexdigest(),probe_sha256={'cli':X.digest(cli),'source':X.digest(source),'graph':X.digest(query)},
                harness_sha256={str(x.relative_to(R)):X.digest(x) for x in paths},cases=rows)
    if selected_first:
        result.update(expectation='selected-first',prior_receipt_sha256=SELECTED_FIRST_PRIOR_SHA256,prior_runner_sha256=SELECTED_FIRST_PRIOR_RUNNER_SHA256,prior_reference_pass=prior['reference_pass'],prior_native_pass=prior['native_pass'],expected_reference_pass=48,expected_native_pass=48)
    return result
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__)
    for k in ('upstream','cli','source','query','output'):a.add_argument(k,type=Path)
    mode=a.add_mutually_exclusive_group();mode.add_argument('--baseline',action='store_true');mode.add_argument('--selected-first',action='store_true')
    p=a.parse_args();d=run(*(getattr(p,k).resolve() for k in ('upstream','cli','source','query')),baseline=p.baseline,selected_first=p.selected_first)
    if p.selected_first:
        # Preserve every checked actual row before the expectation-only gate.
        with p.output.open('x') as out:out.write(json.dumps(d,ensure_ascii=False,indent=2)+'\n')
    else:
        p.output.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n')
    print(d['native_pass'],'/48',[(r['line'],r['rust'].get('failure'))for r in d['cases'] if r['rust']['status']!='passed'])
    if p.selected_first and (d['reference_pass']!=48 or d['native_pass']!=48):raise SystemExit('selected-first expectation failed; actual checked rows retained')
