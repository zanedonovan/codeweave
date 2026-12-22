#!/usr/bin/env python3
"""Replay the complete 14 integration bodies, retaining actual failures."""
import argparse,hashlib,importlib.util,json,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
PORTABLE=HERE.parent/'portable_bodies'/'run.py';RES=HERE.parent/'resolution_bodies'
def mod(k,p):
    m=importlib.util.spec_from_file_location(k,p);v=importlib.util.module_from_spec(m);m.loader.exec_module(v);return v
base=mod('portable_phase13',PORTABLE);old=mod('resolution_phase13',RES/'run.py')
LINES={916,962,992,1031,1068,1108,1164,1204,1254,1312,1372,1430,1483,1518}
def measure(up,exe):
    pinned=base.pinned_tests(up,base.PIN,['resolution']);src=pinned['resolution']
    sites=HERE/'resolution-sites.cjs'
    all_cases=json.loads(subprocess.check_output(['node',sites,up],input=src))
    cases=[c for c in all_cases if c['title'].startswith('Resolution Module Integration Tests ')]
    if {c['line']for c in cases}!=LINES or len(cases)!=14 or sum(c['expect_sites']for c in cases)!=52:raise ValueError('incomplete pinned resolution integration group')
    adapter=HERE/'resolution-adapter.mjs'
    with tempfile.TemporaryDirectory() as w:
        w=Path(w);cli=w/'codeweave';shutil.copy2(exe,cli)
        opts=dict(adapter_path=adapter,support_modules={'resolution-base.mjs':RES/'adapter.mjs'},expected_count=14,pattern='^Resolution Module Integration Tests ',require_assertions=True,alias_names=old.ALIASES)
        ref=base.lane(w,up,cli,False,pinned,**opts);rust=base.lane(w,up,cli,True,pinned,**opts)
        result=old.bind(cases,ref,rust)
        if base.pinned_tests(up,base.PIN,['resolution'])!=pinned:raise ValueError('input changed')
        return dict(upstream=base.PIN,suite_sha256=hashlib.sha256(src).hexdigest(),cli_sha256=base.digest(cli),sources={str(f.relative_to(HERE.parents[1])):base.digest(f) for f in [Path(__file__),adapter,sites,RES/'adapter.mjs',RES/'run.py',PORTABLE]},scope='14 unchanged original Integration Tests. Actual local index, public status/callers, and exact persisted symbol/edge facts. Framework list uses present framework metadata and explicit source-declared dependency evidence from the indexed status (not verified installation). A second resolution in the port is an actual full index pass; its attempted count describes that pass. No unsupported TypeScript operations are mapped to constants.',cases=result)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);p.add_argument('--strict',action='store_true');a=p.parse_args()
    r=measure(a.upstream.resolve(),a.binary.resolve());a.out.write_text(json.dumps(r,indent=2,ensure_ascii=False)+'\n')
    for key in ['reference','rust']:print(key,sum(c[key]['status']=='passed' for c in r['cases']),'/14')
    for c in r['cases']:
        if c['rust']['status']=='failed':print(c['line'],c['rust'])
    if any(c['reference']['status']!='passed' or a.strict and c['rust']['status']!='passed' for c in r['cases']):raise SystemExit(1)
