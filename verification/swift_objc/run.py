#!/usr/bin/env python3
"""Pair 34 selector/attribute SDK bodies and 13 resolver-context bodies, without constructing fake calls."""
import argparse,hashlib,importlib.util,json,re,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent;V=H.parent;P=V/'portable_bodies';select=V/'extended_bodies/select.cjs'
sp=importlib.util.spec_from_file_location('lane_impl',P/'run.py');lane=importlib.util.module_from_spec(sp);sp.loader.exec_module(lane)
GROUPS={'swift-objc-bridge':['Swift → ObjC selector bridging (auto-name rules)','ObjC selector → Swift base name candidates (reverse map)','Source-window attribute detection'],'swift-objc-bridge-resolver':['swiftObjcBridgeResolver integration']}
def run(up,exe):
 pinned=lane.pinned_tests(up,lane.PIN,tuple(GROUPS));manifest=json.loads(subprocess.check_output(['node',select,up],input=json.dumps({n+'.test.ts':dict(source=x.decode(),groups=GROUPS[n]) for n,x in pinned.items()}).encode(),timeout=30));names={(r['file'],r['title']) for r in manifest};assert [sum(r['file']==g+'.test.ts' for r in manifest) for g in GROUPS]==[34,13] and len(names)==47
 args=dict(expected_count=47,require_assertions=True,pattern='^(?:'+'|'.join(map(re.escape,sum(GROUPS.values(),[])))+') ',adapter_path=H/'adapter.mjs',alias_names=('../src/resolution/swift-objc-bridge','../src/resolution/frameworks/swift-objc'))
 with tempfile.TemporaryDirectory() as w:
    base=Path(w);original=lane.lane(base,up,exe,False,pinned,**args);native=lane.lane(base,up,exe,True,pinned,**args)
 assert set(original)==set(native)==names and pinned==lane.pinned_tests(up,lane.PIN,tuple(GROUPS))
 rows=[]
 for t in manifest:
    k=t['file'],t['title'];rr=original[k];nr=native[k];assert rr['status']=='passed' and (nr['status']=='passed' or nr.get('failure','').startswith('AssertionError:')),(k,nr)
    rows.append(dict(**t,reference=rr,rust=nr,level='mock_resolution_context' if 'resolver' in k[0] else 'spelling_or_exposure_sdk'))
 return dict(scope='Unchanged pinned complete bodies; spelling and resolver-mock units (NOT graph-level or runtime verification). Positive ungrounded first-match expectations stay red.',upstream=lane.PIN,binary_sha256=lane.digest(exe),pinned_sources={k:hashlib.sha256(v).hexdigest() for k,v in pinned.items()},harness_sha256={str(x.relative_to(V.parent)):lane.digest(x) for x in [Path(__file__).resolve(),select,P/'run.py',H/'adapter.mjs',V.parent/'crates/extract/examples/swift_objc_probe.rs']},groups={g:{'count':sum(r['file']==g+'.test.ts' for r in rows),'rust':sum(r['file']==g+'.test.ts' and r['rust']['status']=='passed' for r in rows),'reference':sum(r['file']==g+'.test.ts' and r['reference']['status']=='passed' for r in rows)}for g in GROUPS},cases=rows)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('probe',type=Path);p.add_argument('output',type=Path);p.add_argument('--strict',action='store_true');a=p.parse_args();d=run(a.upstream.resolve(),a.probe.resolve());a.output.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n');print(d['groups'])
 if a.strict and any(x['count']!=x['rust'] for x in d['groups'].values()):raise SystemExit(1)
