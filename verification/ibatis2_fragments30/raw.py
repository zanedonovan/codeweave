"""Repeat exact existing 19 graph bodies and 17 raw XML extraction bodies, no new denominator."""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import sys
import tempfile

HERE=Path(__file__).resolve().parent
def load(name,path):
    spec=importlib.util.spec_from_file_location(name,path); module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
    return module
m=load('mapper_repeat',HERE.parent/'mybatis_variants/run.py')
e=load('extract_repeat',HERE.parent/'extraction_bodies/run_extraction.py')
p=m.p
PIN=p.PIN
SUITE='mybatis-extractor-robustness'
LINES=[30,37,44,56,66,78,89,101,110,125,138,152,177,188,198,207,219]
def raw(up,probe):
    sources=e.pinned_tests(up,PIN,(SUITE,))
    selected=e.select(up,sources)
    assert sorted(x['line'] for x in selected.values())==LINES
    assert sum(x['expect_sites']for x in selected.values())==25
    pattern='^(?:'+'|'.join(re.escape(x['title'])for x in selected.values())+')$'
    opts=dict(require_assertions=True,pattern=pattern,expected_count=17,adapter_path=HERE.parent/'extraction_bodies/adapter.mjs',alias_names=e.ALIASES)
    before=p.digest(probe)
    with tempfile.TemporaryDirectory()as d:
        base=Path(d)
        a=e.lane(base,up,probe,False,sources,**opts);z=e.lane(base,up,probe,True,sources,**opts)
    assert before==p.digest(probe) and set(a)==set(z)==set(selected)
    rows=[{**selected[k],'reference':a[k],'rust':z[k]} for k in sorted(selected)]
    assert all(r['reference']['status']=='passed' and r['rust']['status']=='passed'for r in rows)
    return dict(upstream=PIN,source_sha256=hashlib.sha256(sources[SUITE]).hexdigest(),probe_sha256=before,
        adapter_sha256=p.digest(opts['adapter_path']),selector_sha256=p.digest(HERE.parent/'extraction_bodies/sites.cjs'),
        driver_sha256=p.digest(Path(__file__)),runner_sha256=p.digest(HERE.parent/'portable_bodies/run.py'),cases=rows)
def compare(previous,current):
    assert previous['upstream']==current['upstream'] and previous['source_sha256']==current['source_sha256']
    assert previous['cli_sha256']=='17152420f5740820dbda04a5d4f0cfa132fb8e79369279474f15b90084158a0a'
    assert previous['transport_sha256']==current['transport_sha256']
    def ident(x):return (x['file'],x['line'],x['title'],x['expect_sites'],x.get('parameter_id'),x.get('parameter_origin'))
    a={ident(r):r for r in previous['cases']};b={ident(r):r for r in current['cases']}
    assert a.keys()==b.keys()
    assert all(a[k]['reference']==b[k]['reference']for k in a)
    gain=[k[1] for k in a if a[k]['rust']['status']!='passed' and b[k]['rust']['status']=='passed']
    loss=[k[1] for k in a if a[k]['rust']['status']=='passed' and b[k]['rust']['status']!='passed']
    assert gain==[475] and not loss,(gain,loss)
    return dict(prior_passed=sum(r['rust']['status']=='passed' for r in a.values()),
                native_passed=sum(r['rust']['status']=='passed' for r in b.values()),gained=gain,lost=loss)
if __name__=='__main__':
    args=argparse.ArgumentParser(description=__doc__)
    args.add_argument('upstream',type=Path);args.add_argument('cli',type=Path);args.add_argument('probe',type=Path)
    args.add_argument('prior',type=Path);args.add_argument('out',type=Path)
    args.add_argument('--current-framework',type=Path,help='Reuse independently measured exact 19 framework rows.')
    args.add_argument('--current-extraction',type=Path,help='Reuse independently measured exact extraction-bodies result.')
    a=args.parse_args()
    up,cli,probe,prior,out=(v.resolve()for v in (a.upstream,a.cli,a.probe,a.prior,a.out))
    if a.current_framework:
        current=json.loads(a.current_framework.read_text())
        assert current['cli_sha256']==p.digest(cli)
    else:
        current=m.measure(up,cli)
    old=json.loads(prior.read_text())
    summary=compare(old,current)
    if a.current_extraction:
        existing=json.loads(a.current_extraction.read_text())
        assert existing['probe_sha256']==p.digest(probe)
        selected=[x for x in existing['cases'] if x['file']==SUITE+'.test.ts']
        sources=e.pinned_tests(up,PIN,(SUITE,))
        assert existing['test_sha256'][SUITE]==hashlib.sha256(sources[SUITE]).hexdigest()
        expected=e.select(up,sources)
        identity=lambda x:(x['file'],x['line'],x['title'],x['expect_sites'])
        assert {identity(x) for x in selected}=={identity(x) for x in expected.values()}
        assert sorted(x['line']for x in selected)==LINES and sum(x['expect_sites']for x in selected)==25
        assert all(x['reference']['status']=='passed' and x['rust']['status']=='passed' for x in selected)
        xml=dict(upstream=existing['upstream'],source_sha256=existing['test_sha256'][SUITE],probe_sha256=existing['probe_sha256'],
                 cases=selected,existing_receipt_sha256=p.digest(a.current_extraction))
    else:
        xml=raw(up,probe)
    report=dict(summary=summary,previous_sha256=p.digest(prior),framework=current,extraction=xml,
                driver_sha256=p.digest(Path(__file__)),scope='Existing unchanged original assertions only; no new parity rows.')
    out.write_text(json.dumps(report,indent=2)+'\n')
    print(summary,'raw XML',len(xml['cases']))
