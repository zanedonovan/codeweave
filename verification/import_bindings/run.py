#!/usr/bin/env python3
"""Replay 53 exact original imports/dependency tests using real extraction, index and query surfaces."""
import argparse, hashlib, importlib.util, json, os, re, shlex, subprocess, tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
R=H.parents[1]
spec=importlib.util.spec_from_file_location('extract_lane',H.parent/'extraction_bodies/run_extraction.py')
X=importlib.util.module_from_spec(spec);spec.loader.exec_module(X)
groups={
    **{'Import Extraction '+language+' imports':n for language,n in [('Python',7),('Rust',5),('Go',5),('Kotlin',4),('C#',5),('PHP',8),('Ruby',5)]},
    'Import / re-export dependency linking (blast-radius recall)':4,
    'Python import dependency linking (blast-radius recall)':4,
    'Go cross-package composite literals (blast-radius recall)':5,
    'Java annotations (blast-radius recall)':1,
}
def run(up,cli,source,query):
    pin=X.pinned_tests(up,X.PIN,['extraction'])
    selector=H.parent/'extended_bodies/select.cjs'
    cases=json.loads(subprocess.check_output(['node',selector,up],input=json.dumps({'extraction.test.ts':{'source':pin['extraction'].decode(),'groups':list(groups)}}).encode()))
    keys={(r['file'],r['title']) for r in cases}
    assert len(keys)==len(cases)==sum(groups.values())==53 and all(sum(r['title'].startswith(g+' ')for r in cases)==n for g,n in groups.items())
    inventory=json.loads((H.parent/'quality/10e5f3c/vitest-inventory.json').read_bytes())['files']['__tests__/extraction.test.ts']['cases']
    byline={c['line']:c.get('evidence',{})for c in inventory}
    assert all(set(byline[r['line']])<={'raw_parse'} for r in cases) and sum(not byline[r['line']] for r in cases)==11
    modules={'source-core.mjs':X.HERE/'adapter.mjs','graph-query.mjs':H.parent/'graph_bodies/adapter.mjs',
             'old-graph.mjs':H.parent/'extended_bodies/graph-adapter.mjs','cli-core.mjs':H.parent/'portable_bodies/adapter.mjs'}
    opts=dict(adapter_path=H/'adapter.mjs',support_modules=modules,expected_count=53,pattern='^(?:'+'|'.join(map(re.escape,groups))+') ',require_assertions=True,alias_names=X.ALIASES)
    with tempfile.TemporaryDirectory() as work:
        w=Path(work);transport=w/'native-launch';transport.write_text('#!/bin/sh\nif [ "$#" -eq 0 ]; then exec '+shlex.quote(str(source))+'; fi\nexec '+shlex.quote(str(cli))+' "$@"\n');transport.chmod(0o700)
        os.environ['CODEWEAVE_GRAPH_PROBE']=str(query)
        a=X.lane(w,up,transport,False,pin,**opts);b=X.lane(w,up,transport,True,pin,**opts)
    assert a.keys()==b.keys()==keys and pin==X.pinned_tests(up,X.PIN,['extraction'])
    rows=[]
    for r in cases:
        k=r['file'],r['title'];assert a[k]['status']=='passed'
        z=b[k];assert z['status']=='passed' or z.get('failure','').startswith(('AssertionError:','Error: NativeExtractionError:','NativeExtractionError:')),(k,z)
        rows.append(dict(**r,level='published project' if r['line'] in (8698,8722,8764,8782,8802,8828,8845,8865,8893,8911,9046) else 'raw source API',prior=list(byline[r['line']]),reference=a[k],rust=z))
    paths=[Path(__file__),H/'adapter.mjs',selector,Path(X.__file__),H.parent/'portable_bodies/run.py',*modules.values(),R/'crates/extract/examples/portable_body_probe.rs',R/'crates/core/examples/graph_query_probe.rs']
    return dict(upstream=X.PIN,scope='42 single-source extraction and 11 actual indexed/dependent-query bodies. File-level dependency is not runtime dispatch. No rewrites of original assertions.',reference_pass=53,native_pass=sum(r['rust']['status']=='passed'for r in rows),
                suite_sha256=hashlib.sha256(pin['extraction']).hexdigest(),probe_sha256={'cli':X.digest(cli),'source':X.digest(source),'graph':X.digest(query)},
                harness_sha256={str(x.relative_to(R)):X.digest(x) for x in paths},cases=rows)
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__)
    for k in ('upstream','cli','source','query','output'):a.add_argument(k,type=Path)
    p=a.parse_args();d=run(*(getattr(p,k).resolve() for k in ('upstream','cli','source','query')));p.output.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n')
    print(d['native_pass'],'/53',[(r['line'],r['rust'].get('failure'))for r in d['cases'] if r['rust']['status']!='passed'])
