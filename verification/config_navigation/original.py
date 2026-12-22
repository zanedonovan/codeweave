"""Run untouched Vitest sources. A JS-only provider mock API is not a Rust transport."""
import argparse,hashlib,importlib.util,json,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
s=importlib.util.spec_from_file_location('lane',HERE.parent/'portable_bodies/run.py')
lib=importlib.util.module_from_spec(s);s.loader.exec_module(lib)
dig=lambda p: hashlib.sha256(Path(p).read_bytes()).hexdigest()
FILES=('config-secret-redaction','mcp-stale-slice','source-provider')
def measure(up,exe):
    files=lib.pinned_tests(up,lib.PIN,FILES); before=dig(exe)
    with tempfile.TemporaryDirectory() as work:
        ref=lib.lane(Path(work),up,exe,False,files,pattern='.',expected_count=22,require_assertions=True)
        native=lib.lane(Path(work),up,exe,True,{k:v for k,v in files.items() if k!=FILES[-1]},pattern='.',expected_count=13,
            require_assertions=True,alias_names=('../src/index','../src/mcp/tools'),adapter_path=HERE/'adapter.mjs')
    rows=[dict(file=f,title=t,reference=ref[(f,t)],rust=native.get((f,t))) for f,t in sorted(ref)]
    if {r['file'] for r in rows}!={x+'.test.ts' for x in FILES} or dig(exe)!=before:raise ValueError('bad identity')
    result={'upstream':lib.PIN,'binary_sha256':before,'source_sha256':{k:hashlib.sha256(v).hexdigest() for k,v in files.items()},
            'adapter_sha256':dig(HERE/'adapter.mjs'),'runner_sha256':dig(__file__),'lane_sha256':dig(HERE.parent/'portable_bodies/run.py'),
            'scope':'Pinned untouched Vitest assertions. Per-call real Rust stdio; retention enabled to exercise raw stored markers. projectPath is not a server-side checkout. Original provider tests use TypeScript callback mocks not a native API: raw Rust results null for those 9.',
            'cases':rows}
    for f in FILES:
        subset=[r for r in rows if r['file']==f+'.test.ts']
        print(f,len(subset),sum(r['reference']['status']=='passed' for r in subset),sum((r['rust'] or {}).get('status')=='passed' for r in subset))
    return result
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('binary',type=Path);p.add_argument('out',type=Path)
    a=p.parse_args();res=measure(a.upstream.resolve(),a.binary.resolve());a.out.write_text(json.dumps(res,indent=2)+'\n')
    assert all(r['reference']['status']=='passed' for r in res['cases'])
    assert all(r['rust']['status']=='passed' for r in res['cases'] if r['file']=='config-secret-redaction.test.ts')
