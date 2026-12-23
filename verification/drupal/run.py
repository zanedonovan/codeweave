#!/usr/bin/env python3
"""Replay the literal pinned Drupal suite; three node-only mock successes lack source."""
import json,re,sys,os,tempfile,subprocess,importlib.util
from pathlib import Path
HERE=Path(__file__).resolve().parent
PORT=HERE.parent/'portable_bodies'
s=importlib.util.spec_from_file_location('portable',PORT/'run.py');b=importlib.util.module_from_spec(s);s.loader.exec_module(b)
if __name__=='__main__':
    up,sdk,cli,output=map(lambda x:Path(x).resolve(),sys.argv[1:]);pinned=b.pinned_tests(up,b.PIN,['drupal'])
    sites=HERE.parent/'file_views/sites.cjs';src=pinned['drupal']
    rows=json.loads(subprocess.check_output(['node',sites,up],input=json.dumps({'drupal.test.ts':src.decode()}).encode()))
    assert len(rows)==30 and sum(x['expect_sites']for x in rows)==52
    os.environ['DRUPAL_SDK']=str(sdk);pattern='^(?:'+'|'.join(re.escape(c['title']) for c in rows)+')$'
    checked=b.checked_cases
    def inspect_status(report,*args):
        try:return checked(report,*args)
        except Exception:
            for suite in report.get('testResults',[]):
                if suite.get('message'):print(str(suite['message'])[:1300],file=sys.stderr)
            raise
    b.checked_cases=inspect_status
    with tempfile.TemporaryDirectory()as td:
        opts=dict(pattern=pattern,expected_count=30,adapter_path=HERE/'adapter.mjs',support_modules={'portable.mjs':PORT/'adapter.mjs'},alias_names=('../src/resolution/frameworks/drupal','../src/extraction/grammars','../src'),require_assertions=True)
        a,z=[b.lane(Path(td),up,cli,port,pinned,**opts)for port in [False,True]]
    for r in rows:r.update(reference=a[r['file'],r['title']],rust=z[r['file'],r['title']])
    out=dict(upstream=b.PIN,original_sha256=b.digest(up/'__tests__/drupal.test.ts'),sdk_sha256=b.digest(sdk),cli_sha256=b.digest(cli),sources={str(p.relative_to(HERE.parents[1])):b.digest(p) for p in (HERE/'adapter.mjs',Path(__file__).resolve(),PORT/'adapter.mjs',PORT/'run.py',sites)},scope='All original expectations unedited; 4 mock lookups supply no project files. Class hints are not grounded controller targets. E2E asserts only existence of an outgoing edge; strict public proof is separate.',cases=rows)
    output.write_text(json.dumps(out,indent=2)+'\n');print({k:[r['line']for r in rows if r[k]['status']!='passed'] for k in ('reference','rust')},flush=True)
    assert all(r['reference']['status']=='passed' for r in rows) and {r['line']for r in rows if r['rust']['status']!='passed'}=={402,448,493}
