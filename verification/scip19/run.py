"""Measure four entire pinned SCIP suites. Missing native progress/JS worker is never emulated."""
import json,re,sys,os,tempfile,subprocess,importlib.util
from pathlib import Path
H=Path(__file__).resolve().parent;P=H.parent/'portable_bodies'
s=importlib.util.spec_from_file_location('portable',P/'run.py');b=importlib.util.module_from_spec(s);s.loader.exec_module(b)
CASES={'scip-adapter':[154,160,165,170,176,188,195,218,240,257,275,287],'scip-sync':[110,138,180,205,244,275,315,367],'scip-persistence':[51],'scip-derived-bridges':[126,134,143]}
if __name__=='__main__':
    up,sdk,cli,out=map(lambda x:Path(x).resolve(),sys.argv[1:]);pinned=b.pinned_tests(up,b.PIN,list(CASES))
    sha={k:b.digest(v) for k,v in [('scanner',sdk),('cli',cli)]}
    sites=H.parent/'file_views/sites.cjs'
    rows=json.loads(subprocess.check_output(['node',sites,up],input=json.dumps({f'{k}.test.ts':v.decode() for k,v in pinned.items()}).encode()))
    for f,ls in CASES.items():assert sorted(r['line']for r in rows if r['file']==f+'.test.ts')==ls
    assert len(rows)==24 and sum(r['expect_sites']for r in rows)==79
    os.environ['SCIP19_SDK']=str(sdk);worker=up/'dist/extraction/scip-overlay-worker.js';assert worker.is_file()
    with tempfile.TemporaryDirectory()as td:
        root=Path(td)
        for n in ('native','reference'):
            (root/n).mkdir();(root/n/'dist').symlink_to(up/'dist',target_is_directory=True)
        kw=dict(pattern='.',expected_count=24,adapter_path=H/'adapter.mjs',alias_names=('../src/extraction/scip-adapter','../src/extraction/grammars','../src/index','../src'),require_assertions=True)
        a,z=[b.lane(root,up,cli,port,pinned,**kw)for port in [False,True]]
    for r in rows:r.update(reference=a[r['file'],r['title']],rust=z[r['file'],r['title']])
    assert sha=={k:b.digest(v) for k,v in [('scanner',sdk),('cli',cli)]}
    o=dict(upstream=b.PIN,cli_sha256=sha['cli'],sdk_sha256=sha['scanner'],reference_worker_sha256=b.digest(worker),source_sha256={k:b.digest(up/'__tests__'/(k+'.test.ts'))for k in CASES},transport_sha256={str(p.relative_to(H.parents[1])):b.digest(p) for p in (H/'adapter.mjs',Path(__file__).resolve(),sites,P/'run.py')},cases=rows,scope='Raw Vitest comparisons. All four files and assertions intact. Real SDK/common Rust projections + actual CLI writes; no injected per-file answers, event callbacks or worker invocation. Native revision is an atomic snapshot marker, not a byte-identical standalone corpus hash.')
    out.write_text(json.dumps(o,indent=2)+'\n');print({k:[(r['file'],r['line'],r[k].get('failure','')[:120])for r in rows if r[k]['status']!='passed'] for k in ('reference','rust')},flush=True)
    assert all(r['reference']['status']=='passed' for r in rows)
