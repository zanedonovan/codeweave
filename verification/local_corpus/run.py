#!/usr/bin/env python3
"""Measure unchanged Linux original bodies on real CLI and native language selection."""
import argparse,hashlib,importlib.util,json,re,shutil,subprocess,sys,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
V=HERE.parent
LANE=V/'portable_bodies/run.py'
spec=importlib.util.spec_from_file_location('corpus_lane',LANE)
lane=importlib.util.module_from_spec(spec);spec.loader.exec_module(lane)
SITES={'security':[172,181,312,317,329,514,522,529,631,656,679],'unsafe-index-root':[29,35,41,45,55],'is-test-file':[24,31,36,47,56]}
AST=V/'quality/phase16_sites.cjs'
SUP={'cli-core.mjs':V/'portable_bodies/adapter.mjs'}
SOURCES=[LANE,*SUP.values(),AST,HERE/'run.py',HERE/'adapter.mjs',V.parent/'crates/extract/examples/portable_body_probe.rs']
def run(up,cli,probe):
 if not sys.platform.startswith('linux'):raise ValueError('This receipt specifies two Linux non-applicable cases')
 pin=lane.pinned_tests(up,lane.PIN,tuple(SITES));all_rows=[]
 for f,lines in SITES.items():
    inp={'file':f+'.test.ts','source':pin[f].decode(),'lines':lines}
    rows=json.loads(subprocess.check_output(['node',AST,up],input=json.dumps(inp).encode()))
    if sorted(r['line'] for r in rows)!=sorted(lines):raise ValueError('unexpected original sites')
    all_rows.extend(rows)
 omitted={('security.test.ts',329):'upstream Windows-only guard',('unsafe-index-root.test.ts',55):'upstream body returns before assertions on Linux'}
 selected=[r for r in all_rows if(r['file'],r['line']) not in omitted];keys={(r['file'],r['title']) for r in selected}
 if len(keys)!=19:raise ValueError('unexpected selection')
 # Include the Windows-gated title in the runner pattern: the upstream skip,
 # rather than our title filter, prevents that body from running on Linux.
 platform_rows=[r for r in all_rows if (r['file'],r['line'])!=('unsafe-index-root.test.ts',55)]
 pat='^(?:'+'|'.join(re.escape(r['title']) for r in platform_rows)+')$' 
 with tempfile.TemporaryDirectory() as work:
    base=Path(work);pr=base/'extract-probe';exe=base/'codeweave';shutil.copy2(cli,exe);shutil.copy2(probe,pr)
    opts=dict(pattern=pat,expected_count=19,support_modules=SUP,require_assertions=True,adapter_path=HERE/'adapter.mjs',
              alias_names=('../src/utils','../src/index','../src/extraction','../src/directory','../src/search/query-utils'))
    a=lane.lane(base,up,exe,False,pin,**opts);b=lane.lane(base,up,exe,True,pin,**opts)
    if set(a)!=keys or set(b)!=keys or pin!=lane.pinned_tests(up,lane.PIN,tuple(pin)):raise ValueError('suite changed')
    only=next(r for r in all_rows if (r['file'],r['line'])==('unsafe-index-root.test.ts',55))
    empty_suite={'unsafe-index-root':pin['unsafe-index-root']}
    check=base/'noassert';check.mkdir()
    hookopts={**opts,'expected_count':1,'pattern':'^'+re.escape(only['title'])+'$'}
    noassert={}
    for port,mode in ((False,'reference'),(True,'rust')):
        measured=lane.lane(check,up,exe,port,empty_suite,**hookopts)[(only['file'],only['title'])]
        if measured['status']!='failed' or not re.search(r'(at least one assertion|any number of assertion|no assertion|no expect|not called)',measured.get('failure',''),re.I):
            raise ValueError(f'not an observed zero-assertion body: {measured}')
        noassert[mode]=measured['failure']
    return dict(no_assertion_hook= dict(line=55,file=only['file'],**noassert),upstream=lane.PIN,binary_sha256=lane.digest(exe),probe_sha256=lane.digest(pr),
        sources={str(x.relative_to(V.parent)):lane.digest(x) for x in SOURCES},
        suites={f+'.test.ts':hashlib.sha256(v).hexdigest() for f,v in pin.items()},platform='linux',cases=[
            {**r,'reference':a.get((r['file'],r['title'])),'rust':b.get((r['file'],r['title'])),'not_attempted':omitted.get((r['file'],r['line']))} for r in all_rows])
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('upstream','cli','probe','out'):p.add_argument('--'+n,required=True,type=Path)
 opt=p.parse_args();d=run(opt.upstream.resolve(),opt.cli.resolve(),opt.probe.resolve());opt.out.write_text(json.dumps(d,indent=2)+'\n')
 for k in ('reference','rust'):print(k,sum(1 for c in d['cases'] if (c[k] or {}).get('status')=='passed'),'/19 asserted')
 for r in d['cases']:
    if r['reference'] and any(r[k]['status']!='passed' for k in ('reference','rust')):print(r)
 if any(c['reference'] and c['reference']['status']!='passed' for c in d['cases']):raise SystemExit(1)
