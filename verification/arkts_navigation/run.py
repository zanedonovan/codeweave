#!/usr/bin/env python3
"""Replay the same 23 already measured complete ArkTS bodies against the old and current native APIs."""
import argparse,hashlib,importlib.util,json,os,re,shlex,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
R=H.parents[1];VER=H.parent
spec=importlib.util.spec_from_file_location('extract_lane',VER/'extraction_bodies/run_extraction.py')
X=importlib.util.module_from_spec(spec);spec.loader.exec_module(X)
groups={'extraction':['ArkTS Extraction'],'arkts-resolution':['ArkTS attribute-chain resolution precision','ArkTS ohpm workspace import resolution','ArkUI state → build() re-render bridge (assignment-gated)','ArkUI @ohos.events.emitter bridge','ArkUI router bridge (pushUrl literal → @Entry struct)','ohpm main entry (custom barrel + .ts consumer)']}
SITES={'extraction.test.ts':[10897,10931,10939,10950,10958,10970,11018,11023,11035,11063,11090,11095,11100,11109,11122,11157],
       'arkts-resolution.test.ts':[41,115,184,245,293,330,378]}
def run(up,cli,source,query,legacy):
    pin=X.pinned_tests(up,X.PIN,list(groups));selector=VER/'quality/phase16_sites.cjs'
    cases=[]
    for f,ls in SITES.items():
        src=pin[f.removesuffix('.test.ts')].decode()
        rows=json.loads(subprocess.check_output(['node',selector,up],input=json.dumps({'file':f,'source':src,'lines':ls}).encode()))
        assert sorted(x['line']for x in rows)==ls and all(x['condition'] is None and x['parameter_origin']is None for x in rows)
        cases.extend(rows)
    assert len(cases)==23 and sum(c['expect_sites']for c in cases)==69
    modules={'dialects.mjs':VER/'native_dialects/adapter.mjs','source-core.mjs':X.HERE/'adapter.mjs','c-rules.mjs':VER/'c_family_rules/adapter.mjs','graph-query.mjs':VER/'graph_bodies/adapter.mjs','old-graph.mjs':VER/'extended_bodies/graph-adapter.mjs','cli-core.mjs':VER/'portable_bodies/adapter.mjs'}
    opts=dict(adapter_path=VER/'member_ownership/adapter.mjs',support_modules=modules,expected_count=23,
             pattern='^(?:'+'|'.join(re.escape(g)for gs in groups.values()for g in gs)+') ',require_assertions=True,alias_names=tuple(dict.fromkeys((*X.ALIASES[:-1],'../src/index','../src'))))
    with tempfile.TemporaryDirectory() as work:
        w=Path(work);transport=w/'launch';transport.write_text('#!/bin/sh\nif [ "$#" -eq 0 ]; then exec '+shlex.quote(str(source))+'; fi\nexec '+shlex.quote(str(cli))+' "$@"\n');transport.chmod(0o700);os.environ['CODEWEAVE_GRAPH_PROBE']=str(query)
        a=X.lane(w,up,transport,False,pin,**opts);b=X.lane(w,up,transport,True,pin,**opts)
    keys={(c['file'],c['title']) for c in cases};assert a.keys()==b.keys()==keys and pin==X.pinned_tests(up,X.PIN,list(groups))
    rows=[]
    for c in cases:
        k=c['file'],c['title'];assert a[k]['status']=='passed'
        z=b[k];assert z['status']=='passed' or z.get('failure','').startswith(('AssertionError:','TypeError: Cannot read properties of undefined','Error: NativeExtractionError:')), (k,z)
        rows.append(dict(**c,level='raw source API' if c['file']=='extraction.test.ts'else'published project',
                         phase='body_asserted' if z['status']=='passed' else 'native_observation_failed',reference=a[k],rust=z))
    failed={r['line']for r in rows if r['rust']['status']!='passed'}
    if legacy:assert failed=={115,184,245,330,378},failed
    paths=[Path(__file__),opts['adapter_path'],selector,Path(X.__file__),VER/'portable_bodies/run.py',*modules.values(),R/'crates/extract/examples/c_family_probe.rs',R/'crates/core/examples/graph_query_probe.rs']
    return dict(upstream=X.PIN,scope='Same fixed 23 original bodies; already in .68 terminal paired ledger. New paired denominator zero.',legacy=legacy,reference_pass=23,native_pass=sum(r['rust']['status']=='passed' for r in rows),
                suite_sha256={k:hashlib.sha256(v).hexdigest()for k,v in pin.items()},probe_sha256={'cli':X.digest(cli),'source':X.digest(source),'graph':X.digest(query)},harness_sha256={str(x.relative_to(R)):X.digest(x)for x in paths},cases=rows)
if __name__=='__main__':
    a=argparse.ArgumentParser()
    for k in ('upstream','cli','source','query','output'):a.add_argument(k,type=Path)
    a.add_argument('--legacy',action='store_true');p=a.parse_args();d=run(*(getattr(p,k).resolve()for k in ('upstream','cli','source','query')),p.legacy);p.output.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n');print(d['native_pass'],'/23',[(r['file'],r['line'],r['rust'].get('failure'))for r in d['cases']if r['rust']['status']!='passed'])
