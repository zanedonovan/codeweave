#!/usr/bin/env python3
"""Replay 15 unmodified callback synthesis bodies and 16 full language guard assertions."""
import argparse,hashlib,importlib.util,json,os,re,shutil,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent;V=H.parent;P=V/'portable_bodies';X=V/'extended_bodies';E=V/'extraction_bodies'
s=importlib.util.spec_from_file_location('lane_impl',P/'run.py');lane=importlib.util.module_from_spec(s);s.loader.exec_module(lane)
GROUPS={'graph':{'c-fnptr-synthesizer':['c-fnptr dispatch synthesizer']},'extract':{'extraction':['Import Extraction '+t for t in ['TypeScript/JavaScript imports','Java imports','C++ out-of-line template method receivers (#1286)']]}}
def report(profile,up,exe,observer):
 groups=GROUPS[profile];pinned=lane.pinned_tests(up,lane.PIN,tuple(groups));groups2=sum(groups.values(),[])
 opts=dict(expected_count=15 if profile=='graph' else 16,require_assertions=True,pattern='^(?:'+'|'.join(map(re.escape,groups2))+') ')
 if profile=='graph': adapter=H/'graph-adapter.mjs'; libs={'cli-core.mjs':P/'adapter.mjs'};aliases=('../src/resolution/c-fnptr-synthesizer','../src')
 else: adapter=X/'extract-adapter.mjs';libs={'source-core.mjs':E/'adapter.mjs'};aliases=('../src/extraction/languages/c-cpp','../src/extraction/tree-sitter','../src/extraction/grammars','../src/extraction','../src/utils','../src')
 manifest=json.loads(subprocess.check_output(['node',X/'select.cjs',up],input=json.dumps({n+'.test.ts':dict(source=x.decode(),groups=groups[n]) for n,x in pinned.items()}).encode(),timeout=30));names={(row['file'],row['title']) for row in manifest}
 assert len(names)==len(manifest)==opts['expected_count']
 with tempfile.TemporaryDirectory() as w:
    base=Path(w);binary=base/'subject';shutil.copy2(exe,binary)
    if observer and profile=='graph': relay=base/'observer';shutil.copy2(observer,relay);os.environ['CODEWEAVE_C_OBSERVER']=str(relay)
    else: os.environ.pop('CODEWEAVE_C_OBSERVER',None)
    try:
       kw=dict(adapter_path=adapter,support_modules=libs,alias_names=aliases,**opts);ref=lane.lane(base,up,binary,False,pinned,**kw);nat=lane.lane(base,up,binary,True,pinned,**kw)
    finally:os.environ.pop('CODEWEAVE_C_OBSERVER',None)
    assert set(ref)==set(nat)==names and pinned==lane.pinned_tests(up,lane.PIN,tuple(groups))
    rows=[]
    for row in manifest:
       k=row['file'],row['title'];r=dict(nat[k]);fail=r.get('failure','')
       r['phase']='body_asserted' if r['status']=='passed' else ('native_observer_unavailable' if 'NATIVE_CAPABILITY_UNAVAILABLE' in fail else ('native_extraction_refused' if 'NativeExtractionError' in fail else 'body_assertion_failed'))
       rows.append(dict(**row,reference=ref[k],rust=r))
    return dict(binary_sha256=lane.digest(binary),observer_sha256=lane.digest(relay) if observer and profile=='graph' else None,pinned_sources={k:hashlib.sha256(v).hexdigest() for k,v in pinned.items()},harness_sha256={str(f.relative_to(V)):lane.digest(f) for f in (Path(__file__).resolve(),P/'run.py',X/'select.cjs',adapter,*libs.values())},reference_passed=sum(r['reference']['status']=='passed' for r in rows),native_passed=sum(r['rust']['status']=='passed' for r in rows),cases=rows)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('cli',type=Path);p.add_argument('extract',type=Path);p.add_argument('output',type=Path);p.add_argument('--observer',type=Path);p.add_argument('--strict',action='store_true');a=p.parse_args()
 d={'upstream':lane.PIN,'scope':'Untouched Vitest bodies. Graph: actual CLI and scoped SQLite facts (14), genuine native read-only second C dispatch pass when present (one). Extract: 16 actual Rust library comparisons. No full coverage or whole language guarantee.'}
 for profile,exe in [('graph',a.cli),('extract',a.extract)]:
    r=d[profile]=report(profile,a.upstream.resolve(),exe.resolve(),a.observer);print(profile,r['reference_passed'],r['native_passed'],len(r['cases']),flush=True)
 a.output.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n');bad=any(d[k]['reference_passed']!=len(d[k]['cases']) or a.strict and d[k]['native_passed']!=len(d[k]['cases']) for k in ('graph','extract'))
 if bad:raise SystemExit(1)
