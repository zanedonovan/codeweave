#!/usr/bin/env python3
"""Replay 31 exact original native-dialect and relationship tests using real extraction, index and query surfaces."""
import argparse, hashlib, importlib.util, json, os, re, shlex, subprocess, tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
R=H.parents[1]
spec=importlib.util.spec_from_file_location('extract_lane',H.parent/'extraction_bodies/run_extraction.py')
X=importlib.util.module_from_spec(spec);spec.loader.exec_module(X)
groups={
 'Import Extraction Metal shader extraction (#1121)':3,
 'Import Extraction CUDA extraction (#387)':8,
 'Kotlin Multiplatform expect/actual':2,'C++ free-function name extraction':1,
 'Static-member / value-read references':2,'Cross-language type/import gate (RN name collisions)':2,
 'Same-directory include + KMP import resolution':2,'Objective-C messages, class receivers, and #import':1,
 'Objective-C Extraction':7,'Regression: issue-specific extraction fixes':3,
}
def run(up,cli,source,query,baseline=False):
    pin=X.pinned_tests(up,X.PIN,['extraction'])
    selector=H.parent/'extended_bodies/select.cjs'
    cases=json.loads(subprocess.check_output(['node',selector,up],input=json.dumps({'extraction.test.ts':{'source':pin['extraction'].decode(),'groups':list(groups)}}).encode()))
    keys={(r['file'],r['title']) for r in cases}
    assert len(keys)==len(cases)==sum(groups.values())==31 and all(sum(r['title'].startswith(g+' ')for r in cases)==n for g,n in groups.items())
    inventory=json.loads((H.parent/'quality/57dc010/vitest-inventory.json').read_bytes())['files']['__tests__/extraction.test.ts']['cases']
    byline={c['line']:c.get('evidence',{})for c in inventory}
    assert all(set(byline[r['line']])<={'raw_parse','specialist_parse'} for r in cases) and sum(not byline[r['line']] for r in cases)==19
    modules={'source-core.mjs':X.HERE/'adapter.mjs','c-rules.mjs':H.parent/'c_family_rules/adapter.mjs','graph-query.mjs':H.parent/'graph_bodies/adapter.mjs',
             'old-graph.mjs':H.parent/'extended_bodies/graph-adapter.mjs','cli-core.mjs':H.parent/'portable_bodies/adapter.mjs'}
    opts=dict(adapter_path=H/'adapter.mjs',support_modules=modules,expected_count=31,pattern='^(?:'+'|'.join(map(re.escape,groups))+') ',require_assertions=True,alias_names=X.ALIASES)
    with tempfile.TemporaryDirectory() as work:
        w=Path(work);transport=w/'native-launch';transport.write_text('#!/bin/sh\nif [ "$#" -eq 0 ]; then exec '+shlex.quote(str(source))+'; fi\nexec '+shlex.quote(str(cli))+' "$@"\n');transport.chmod(0o700)
        os.environ['CODEWEAVE_GRAPH_PROBE']=str(query)
        a=X.lane(w,up,transport,False,pin,**opts);b=X.lane(w,up,transport,True,pin,**opts)
    assert a.keys()==b.keys()==keys and pin==X.pinned_tests(up,X.PIN,['extraction'])
    rows=[]
    for r in cases:
        k=r['file'],r['title'];assert a[k]['status']=='passed'
        z=b[k];assert z['status']=='passed' or z.get('failure','').startswith(('AssertionError:','Error: NativeExtractionError:','NativeExtractionError:')) or baseline and z.get('failure','').startswith('Error: Missing frozen SDK operation'),(k,z)
        rows.append(dict(**r,level='published project' if r['line'] in (5193,5272,5603,5738,5781,5819,5861,6196,6224,6596) else 'raw source API',prior=list(byline[r['line']]),phase='body_asserted' if z['status']=='passed' else 'missing_sdk' if 'Missing frozen SDK' in z.get('failure','') else 'parse_refused' if 'NativeExtractionError:' in z.get('failure','') else 'body_assertion_failed',reference=a[k],rust=z))
    paths=[Path(__file__),H/'adapter.mjs',selector,Path(X.__file__),H.parent/'portable_bodies/run.py',*modules.values(),R/'crates/extract/examples/c_family_probe.rs',R/'crates/core/examples/graph_query_probe.rs']
    return dict(upstream=X.PIN,scope='21 source-helper/declaration and 10 published project bodies. No GPU runtime claims. No rewrites of original assertions.',reference_pass=31,native_pass=sum(r['rust']['status']=='passed'for r in rows),
                suite_sha256=hashlib.sha256(pin['extraction']).hexdigest(),probe_sha256={'cli':X.digest(cli),'source':X.digest(source),'graph':X.digest(query)},
                harness_sha256={str(x.relative_to(R)):X.digest(x) for x in paths},cases=rows)
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__)
    for k in ('upstream','cli','source','query','output'):a.add_argument(k,type=Path)
    a.add_argument('--baseline',action='store_true');p=a.parse_args();d=run(*(getattr(p,k).resolve() for k in ('upstream','cli','source','query')),baseline=p.baseline);p.output.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n')
    print(d['native_pass'],'/31',[(r['line'],r['rust'].get('failure'))for r in d['cases'] if r['rust']['status']!='passed'])
