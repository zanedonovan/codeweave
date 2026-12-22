#!/usr/bin/env python3
"""Pair the eight predeclared *complete* original describes with the real cg_extract API."""
import argparse,hashlib,importlib.util,json,re,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
EXT=HERE.parent/'extended_bodies'; PURE=HERE.parent/'extraction_bodies'
spec=importlib.util.spec_from_file_location('lane_impl',HERE.parent/'portable_bodies/run.py')
lane=importlib.util.module_from_spec(spec);spec.loader.exec_module(lane)
GROUPS={
 'extraction':['Import Extraction '+t for t in [
    'C++ namespace qualifiedName prefixing','C++ forward declarations do not mint phantom class nodes (#1093)',
    'C++ reference-return method/function names (#1093 follow-up)','C++ user-defined conversion operator names (#1093 follow-up)',
    'C++ explicit operator-call refs (#1247)','C/C++ imports']],
 'cpp-preparse-defusal':['openPureVirtualBodies (pure-virtual declarations get method nodes)',
                        'defuseDeclArgMacroCalls (declaration-argument macro statements)']}
COUNTS=(4,3,3,3,7,7,5,6)
ALIASES=('../src/extraction/languages/c-cpp','../src/extraction/tree-sitter','../src/extraction/grammars','../src/extraction','../src/utils','../src')
def report(up,probe):
 pinned=lane.pinned_tests(up,lane.PIN,tuple(GROUPS));data={k+'.test.ts':dict(source=x.decode(),groups=GROUPS[k]) for k,x in pinned.items()}
 selected=json.loads(subprocess.check_output(['node',EXT/'select.cjs',up],input=json.dumps(data).encode(),timeout=30))
 groups=sum(GROUPS.values(),[])
 if len(selected)!=38 or tuple(sum(c['title'].startswith(g+' ') for c in selected) for g in groups)!=COUNTS: raise ValueError('declared groups differ')
 names={(c['file'],c['title']) for c in selected};assert len(names)==len(selected)
 opt=dict(pattern='^(?:'+'|'.join(map(re.escape,groups))+') ',expected_count=38,adapter_path=EXT/'extract-adapter.mjs',support_modules={'source-core.mjs':PURE/'adapter.mjs'},alias_names=ALIASES,require_assertions=True)
 with tempfile.TemporaryDirectory() as w:
    base=Path(w);exe=base/'probe';shutil.copy2(probe,exe)
    reference=lane.lane(base,up,exe,False,pinned,**opt);native=lane.lane(base,up,exe,True,pinned,**opt)
    if lane.pinned_tests(up,lane.PIN,tuple(GROUPS))!=pinned or set(reference)!=names or set(native)!=names: raise ValueError('missing or changed original bodies')
    result=[]
    for c in selected:
        k=c['file'],c['title']; s=dict(native[k]); failure=s.get('failure','')
        s['phase']='body_asserted' if s['status']=='passed' else ('native_extraction_refused' if 'NativeExtractionError' in failure else 'body_assertion_failed')
        if s['status']!='passed' and ('UNSUPPORTED_' in failure or 'BROKEN_' in failure): raise ValueError('adapter error: '+failure)
        result.append(dict(**c,reference=reference[k],rust=s))
    return dict(upstream=lane.PIN,profile='cpp-boundaries',scope='38 whole original Vitest bodies against original TypeScript/WASM and actual Rust cg_extract::extract_raw; no persisted graph, runtime or global coverage claim.',binary_sha256=lane.digest(exe),source_sha256={k:hashlib.sha256(v).hexdigest() for k,v in pinned.items()},adapters_sha256={str(f.relative_to(HERE.parent)):lane.digest(f) for f in (Path(__file__).resolve(), HERE.parent/'portable_bodies/run.py', EXT/'select.cjs', EXT/'extract-adapter.mjs', PURE/'adapter.mjs')},describes=GROUPS,reference_passed=sum(c['reference']['status']=='passed' for c in result),native_passed=sum(c['rust']['status']=='passed' for c in result),total=len(result),cases=result)
def main():
 p=argparse.ArgumentParser();p.add_argument('upstream',type=Path);p.add_argument('probe',type=Path);p.add_argument('output',type=Path);p.add_argument('--strict',action='store_true');a=p.parse_args()
 d=report(a.upstream.resolve(),a.probe.resolve());a.output.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n');print({k:d[k] for k in ('reference_passed','native_passed','total')})
 for c in d['cases']:
    if c['rust']['status']!='passed':print(c['line'],c['title'],c['rust'])
 if d['reference_passed']!=38 or a.strict and d['native_passed']!=38:raise SystemExit(1)
if __name__=='__main__':main()
