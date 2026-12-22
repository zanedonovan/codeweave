#!/usr/bin/env python3
"""Run the pinned 20 + 29 full function/value-reference tests against both actual engines."""
import argparse,hashlib,importlib.util,json,re,shutil,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent;V=H.parent;P=V/'portable_bodies';select=V/'extended_bodies/select.cjs'
s=importlib.util.spec_from_file_location('lane_impl',P/'run.py');lane=importlib.util.module_from_spec(s);s.loader.exec_module(lane)
GROUPS={'function-ref':'Function-as-value capture (#756)','value-reference-edges':'value-reference edges'}
def run(up,exe):
 pinned=lane.pinned_tests(up,lane.PIN,tuple(GROUPS));manifest=json.loads(subprocess.check_output(['node',select,up],input=json.dumps({n+'.test.ts':dict(source=x.decode(),groups=[GROUPS[n]]) for n,x in pinned.items()}).encode(),timeout=30));names={(r['file'],r['title']) for r in manifest}
 assert len(names)==len(manifest)==49 and [sum(row['file']==g+'.test.ts' for row in manifest) for g in GROUPS]==[20,29]
 args=dict(expected_count=49,require_assertions=True,pattern='^(?:'+'|'.join(map(re.escape,GROUPS.values()))+') ',adapter_path=H/'adapter.mjs',support_modules={'cli-core.mjs':P/'adapter.mjs'},alias_names=('../src/extraction/grammars','../src'))
 with tempfile.TemporaryDirectory() as w:
    base=Path(w);binary=base/'subject';shutil.copy2(exe,binary)
    ref=lane.lane(base,up,binary,False,pinned,**args);nat=lane.lane(base,up,binary,True,pinned,**args)
    assert set(ref)==set(nat)==names and pinned==lane.pinned_tests(up,lane.PIN,tuple(GROUPS))
    for result in nat.values():
       assert result['status']=='passed' or result.get('failure','').startswith(('AssertionError:', 'Error: NativeExtractionRefused:')),result
    rows=[]
    for row in manifest:
       k=row['file'],row['title'];r=dict(nat[k]);r['phase']='body_asserted' if r['status']=='passed' else ('native_extraction_refused' if 'snapshot unchanged on error' in r.get('failure','') else 'body_assertion_failed')
       rows.append(dict(**row,reference=ref[k],rust=r))
    return dict(upstream=lane.PIN,scope='49 complete unchanged original Vitest bodies. Real public node lookup/traversal and scoped published graph edge JSON; real SQL residuals (no missing-API skip). Not general language or runtime parity.',binary_sha256=lane.digest(binary),pinned_sources={k:hashlib.sha256(v).hexdigest() for k,v in pinned.items()},harness_sha256={str(f.relative_to(V)):lane.digest(f) for f in (Path(__file__).resolve(),P/'run.py',select,H/'adapter.mjs',P/'adapter.mjs')},groups={g:{'count':sum(r['file']==g+'.test.ts' for r in rows),'rust':sum(r['file']==g+'.test.ts' and r['rust']['status']=='passed' for r in rows),'reference':sum(r['file']==g+'.test.ts' and r['reference']['status']=='passed' for r in rows)}for g in GROUPS},cases=rows)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('cli',type=Path);p.add_argument('output',type=Path);p.add_argument('--strict',action='store_true');a=p.parse_args()
 d=run(a.upstream.resolve(),a.cli.resolve());a.output.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n');print(d['groups'])
 if any(r['count']!=r['reference'] or a.strict and r['count']!=r['rust'] for r in d['groups'].values()):raise SystemExit(1)
