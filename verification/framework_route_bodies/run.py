#!/usr/bin/env python3
"""Replay 28 whole route-fragment bodies: never use snippets as evidence of deployment."""
import argparse,hashlib,importlib.util,json,os,re,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
PORTABLE=HERE.parent/'portable_bodies'/'run.py'
m=importlib.util.spec_from_file_location('framework_portable',PORTABLE);base=importlib.util.module_from_spec(m);m.loader.exec_module(base)
LINES={52,71,78,84,93,100,111,124,135,147,160,171,183,194,205,216,895,915,921,1547,1551,1556,1561,1566,1572,1618,1633,1648}
def measure(up,exe):
    pinned=base.pinned_tests(up,base.PIN,['frameworks']);src=pinned['frameworks'];sites=HERE.parent/'file_views'/'sites.cjs'
    all_cases=json.loads(subprocess.check_output(['node',sites,up],input=json.dumps({'frameworks.test.ts':src.decode()}).encode()))
    cases=[c for c in all_cases if c['line'] in LINES];keys={(c['file'],c['title']):c for c in cases}
    if len(all_cases)!=113 or {c['line']for c in cases}!=LINES or len(keys)!=28 or sum(c['expect_sites']for c in cases)!=65:raise ValueError('incomplete pinned framework inventory')
    adapter=HERE/'adapter.mjs'
    pattern='^(?:'+'|'.join(re.escape(c['title']) for c in cases)+')$'
    with tempfile.TemporaryDirectory() as w:
        w=Path(w);sdk=w/'sdk';shutil.copy2(exe,sdk);os.environ['CODEWEAVE_ROUTE_SDK']=str(sdk)
        opts=dict(adapter_path=adapter,expected_count=28,pattern=pattern,require_assertions=True,alias_names=tuple('../src/resolution/frameworks/'+v for v in ['python','astro','play'])+('../src/extraction/grammars',))
        ref=base.lane(w,up,sdk,False,pinned,**opts);rust=base.lane(w,up,sdk,True,pinned,**opts)
        if ref.keys()!=keys.keys() or rust.keys()!=keys.keys() or base.pinned_tests(up,base.PIN,['frameworks'])!=pinned:raise ValueError('unexpected selection/changed input')
        files=[Path(__file__),adapter,PORTABLE,sites]
        return dict(upstream=base.PIN,original_sha256=hashlib.sha256(src).hexdigest(),sdk_sha256=base.digest(sdk),sources={str(f.relative_to(HERE.parents[1])):base.digest(f) for f in files},scope='28 of 113 original declaration sites with original assertions, using the explicitly selected native Rust framework inspection of the literal path/snippet. Not project graph, package/runtime registration, HTTP serving, or complete framework parity.',cases=[{**v,'reference':ref[k],'rust':rust[k]}for k,v in keys.items()])
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('probe',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    r=measure(a.upstream.resolve(),a.probe.resolve());a.out.write_text(json.dumps(r,indent=2,ensure_ascii=False)+'\n')
    for key in ['reference','rust']:print(key,sum(c[key]['status']=='passed' for c in r['cases']),'/28')
    bad=[x for x in r['cases'] if any(x[k]['status']!='passed' for k in ['reference','rust'])]
    if bad:print(bad);raise SystemExit(1)
