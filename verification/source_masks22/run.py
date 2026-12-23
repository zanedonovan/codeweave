#!/usr/bin/env python3
"""Replay 69 pinned unchanged observations across 27 source declarations."""
import argparse,hashlib,importlib.util,json,os,re,shlex,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
R=H.parents[1];VER=H.parent
spec=importlib.util.spec_from_file_location('extract_lane',VER/'extraction_bodies/run_extraction.py')
X=importlib.util.module_from_spec(spec);spec.loader.exec_module(X)
FILES=['extraction','strip-comments','strip-cstyle-differential']
BASE='8ec7594'
def run(up,cli,source,query,mask,historical):
    pin=X.pinned_tests(up,X.PIN,FILES);selector=H/'subjects.cjs'
    cases=json.loads(subprocess.check_output(['node',selector,up],input=json.dumps({k:v.decode() for k,v in pin.items()}).encode()));keys={(c['file'],c['title']) for c in cases}
    counts={(c['file'],c['line']):c['expect_sites'] for c in cases}
    assert len(keys)==len(cases)==69 and len(counts)==27 and sum(counts.values())==57
    modules={'member-source.mjs':VER/'member_ownership/adapter.mjs','dialects.mjs':VER/'native_dialects/adapter.mjs','source-core.mjs':X.HERE/'adapter.mjs','c-rules.mjs':VER/'c_family_rules/adapter.mjs','graph-query.mjs':VER/'graph_bodies/adapter.mjs','old-graph.mjs':VER/'extended_bodies/graph-adapter.mjs','cli-core.mjs':VER/'portable_bodies/adapter.mjs'}
    opts=dict(adapter_path=H/'adapter.mjs',support_modules=modules,expected_count=69,pattern='^(?:stripCommentsForRegex |stripCStyle segment-builder vs split-based oracle |Import Extraction Liquid imports |Liquid Shopify JSON template section resolution )',require_assertions=True,alias_names=tuple(dict.fromkeys((*X.ALIASES[:-1],'../src/resolution/strip-comments','../src/index','../src'))))
    with tempfile.TemporaryDirectory() as work:
        w=Path(work);transport=w/'launch';transport.write_text('#!/bin/sh\nif [ "$#" -eq 0 ]; then exec '+shlex.quote(str(source))+'; fi\nexec '+shlex.quote(str(cli))+' "$@"\n');transport.chmod(0o700);os.environ['CODEWEAVE_GRAPH_PROBE']=str(query)
        baseline_blob=None
        if historical:
            mask=w/'native_mask'
            original=subprocess.check_output(['git','-C',R,'cat-file','blob',BASE+':crates/kernel/src/cfnptr.rs']);baseline_blob=hashlib.sha256(original).hexdigest();(w/'cfnptr.rs').write_bytes(original)
            (w/'mask_io.rs').write_bytes((R/'crates/extract/examples/support/mask_io.rs').read_bytes());(w/'native.rs').write_bytes((H/'baseline.rs').read_bytes());subprocess.run(['rustc','--edition=2021','-Awarnings',w/'native.rs','-o',mask],check=True)
        mask_digest=X.digest(mask);os.environ['CG_MASK_PROBE']=str(mask)
        a={};b={}
        for ng,(files,expected,aliases) in enumerate([(['extraction'],6,tuple(x for x in opts['alias_names']if x!='../src/resolution/strip-comments')),(['strip-comments','strip-cstyle-differential'],63,('../src/resolution/strip-comments',))]):
            sub={k:pin[k]for k in files};d=w/f'group{ng}';d.mkdir()
            opt=opts|dict(expected_count=expected,alias_names=aliases)
            a.update(X.lane(d,up,transport,False,sub,**opt));b.update(X.lane(d,up,transport,True,sub,**opt))
    assert a.keys()==b.keys()==keys and pin==X.pinned_tests(up,X.PIN,FILES)
    rows=[]
    for c in cases:
        k=c['file'],c['title'];assert a[k]['status']=='passed'
        z=b[k];assert z['status']=='passed' or z.get('failure','').startswith(('AssertionError:','TypeError: Cannot read properties of undefined','Error: NativeExtractionError:','Error: NativeProjectionUnavailable:')), (k,z)
        sdk=not c['title'].startswith('Liquid Shopify JSON template section resolution ')
        rows.append(dict(**c,level='raw source API' if sdk else 'published project',phase='body_asserted' if z['status']=='passed' else 'native_operation_unavailable' if 'NativeProjectionUnavailable:' in z.get('failure','') else 'native_observation_failed',reference=a[k],rust=z))
    paths=[Path(__file__),H/'adapter.mjs',selector,Path(X.__file__),VER/'portable_bodies/run.py',*modules.values(),R/'crates/extract/examples/c_family_probe.rs',R/'crates/core/examples/graph_query_probe.rs',H/'baseline.rs',R/'crates/extract/examples/support/mask_io.rs',R/'crates/extract/examples/source_mask.rs']
    return dict(upstream=X.PIN,baseline_module_sha256=baseline_blob,mask_probe_sha256=mask_digest,reference_pass=69,native_pass=sum(r['rust']['status']=='passed' for r in rows),suite_sha256={k:hashlib.sha256(v).hexdigest()for k,v in pin.items()},probe_sha256={'cli':X.digest(cli),'source':X.digest(source),'graph':X.digest(query)},harness_sha256={str(x.relative_to(R)):X.digest(x)for x in paths},cases=rows)
if __name__=='__main__':
    a=argparse.ArgumentParser()
    for k in ('upstream','cli','source','query','output'):a.add_argument(k,type=Path)
    a.add_argument('--mask',type=Path);a.add_argument('--baseline',action='store_true');p=a.parse_args();assert bool(p.mask)!=p.baseline;d=run(*(getattr(p,k).resolve() for k in ('upstream','cli','source','query')),mask=p.mask.resolve() if p.mask else None,historical=p.baseline);p.output.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n');print(d['native_pass'],'/69',[(r['file'],r['line'],r['rust'].get('failure'))for r in d['cases'] if r['rust']['status']!='passed'])
