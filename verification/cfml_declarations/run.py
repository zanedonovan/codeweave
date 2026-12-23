#!/usr/bin/env python3
"""Replay 40 pinned unchanged CFML declaration and navigation tests."""
import argparse,hashlib,importlib.util,json,os,re,shlex,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
R=H.parents[1];VER=H.parent
spec=importlib.util.spec_from_file_location('extract_lane',VER/'extraction_bodies/run_extraction.py')
X=importlib.util.module_from_spec(spec);spec.loader.exec_module(X)
groups={'extraction':['CFML Extraction'],'cfml-inheritance-resolution':['CFML component-path inheritance resolution (#1152)'],'cfml-receiver-inference':['CFML receiver-type inference']}
def run(up,cli,source,query):
    pin=X.pinned_tests(up,X.PIN,list(groups));selector=VER/'extended_bodies/select.cjs'
    inputs={k+'.test.ts':dict(source=s.decode(),groups=groups[k]) for k,s in pin.items()}
    cases=json.loads(subprocess.check_output(['node',selector,up],input=json.dumps(inputs).encode()));keys={(c['file'],c['title']) for c in cases};assert len(keys)==len(cases)==40 and sum(c["expect_sites"] for c in cases)==83
    modules={'member-source.mjs':VER/'member_ownership/adapter.mjs','dialects.mjs':VER/'native_dialects/adapter.mjs','source-core.mjs':X.HERE/'adapter.mjs','c-rules.mjs':VER/'c_family_rules/adapter.mjs','graph-query.mjs':VER/'graph_bodies/adapter.mjs','old-graph.mjs':VER/'extended_bodies/graph-adapter.mjs','cli-core.mjs':VER/'portable_bodies/adapter.mjs'}
    opts=dict(adapter_path=H/'adapter.mjs',support_modules=modules,expected_count=40,pattern='^(?:'+'|'.join(re.escape(g)for gs in groups.values()for g in gs)+') ',require_assertions=True,alias_names=tuple(dict.fromkeys((*X.ALIASES[:-1],'../src/index','../src'))))
    with tempfile.TemporaryDirectory() as work:
        w=Path(work);transport=w/'launch';transport.write_text('#!/bin/sh\nif [ "$#" -eq 0 ]; then exec '+shlex.quote(str(source))+'; fi\nexec '+shlex.quote(str(cli))+' "$@"\n');transport.chmod(0o700);os.environ['CODEWEAVE_GRAPH_PROBE']=str(query)
        a=X.lane(w,up,transport,False,pin,**opts);b=X.lane(w,up,transport,True,pin,**opts)
    assert a.keys()==b.keys()==keys and pin==X.pinned_tests(up,X.PIN,list(groups))
    rows=[]
    for c in cases:
        k=c['file'],c['title'];assert a[k]['status']=='passed'
        z=b[k];assert z['status']=='passed' or z.get('failure','').startswith(('AssertionError:','TypeError: Cannot read properties of undefined','Error: NativeExtractionError:')), (k,z)
        sdk=c['file']=='extraction.test.ts'
        rows.append(dict(**c,level='raw source API' if sdk else 'published project',phase='body_asserted' if z['status']=='passed' else 'native_observation_failed',reference=a[k],rust=z))
    paths=[Path(__file__),H/'adapter.mjs',selector,Path(X.__file__),VER/'portable_bodies/run.py',*modules.values(),R/'crates/extract/examples/c_family_probe.rs',R/'crates/core/examples/graph_query_probe.rs']
    return dict(upstream=X.PIN,reference_pass=40,native_pass=sum(r['rust']['status']=='passed' for r in rows),suite_sha256={k:hashlib.sha256(v).hexdigest()for k,v in pin.items()},probe_sha256={'cli':X.digest(cli),'source':X.digest(source),'graph':X.digest(query)},harness_sha256={str(x.relative_to(R)):X.digest(x)for x in paths},cases=rows)
if __name__=='__main__':
    a=argparse.ArgumentParser()
    for k in ('upstream','cli','source','query','output'):a.add_argument(k,type=Path)
    p=a.parse_args();d=run(*(getattr(p,k).resolve() for k in ('upstream','cli','source','query')));p.output.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n');print(d['native_pass'],'/40',[(r['file'],r['line'],r['rust'].get('failure'))for r in d['cases'] if r['rust']['status']!='passed'])
