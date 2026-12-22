"""Unmodified blast/ranking Vitest bodies: reference vs actual native MCP text."""
import argparse,hashlib,importlib.util,json,os,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
def h(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
ss=importlib.util.spec_from_file_location('lane',HERE.parent/'portable_bodies/run.py')
lib=importlib.util.module_from_spec(ss);ss.loader.exec_module(lib)
FILES=['explore-blast-radius','explore-corroboration-ranking']
def run(up,cli,out):
    inputs=lib.pinned_tests(up,lib.PIN,FILES);start=h(cli);ast=HERE.parent/'scoped_navigation/sites.cjs'
    with tempfile.TemporaryDirectory() as w:
        raw=lib.lane(Path(w),up,cli,False,inputs,pattern='.',expected_count=6,require_assertions=True)
        fixture=out/'inputs';fixture.mkdir();os.environ['CODEWEAVE_IMPACT_CAPTURE']=str(fixture)
        try:
            native=lib.lane(Path(w),up,cli,True,inputs,pattern='.',expected_count=6,require_assertions=True,
                alias_names=('../src/mcp/tools','../src/index'),adapter_path=HERE/'adapter.mjs',
                support_modules={'native_stdio.mjs':HERE.parent/'config_navigation/adapter.mjs'})
        finally:del os.environ['CODEWEAVE_IMPACT_CAPTURE']
    if start!=h(cli) or len(raw)!=6 or set(raw)!=set(native): raise ValueError('subject or inventory changed')
    loc=json.loads(subprocess.check_output(['node',ast,up],input=json.dumps({n+'.test.ts':s.decode() for n,s in inputs.items()}).encode()))
    si={(r['file'],r['title']):r for r in loc}
    if set(si)!=set(raw):raise ValueError('declaration mismatch')
    rows=[dict(**si[k],reference=raw[k],native=native[k]) for k in sorted(raw)]
    hashes={str(p.relative_to(fixture)):h(p) for p in sorted(fixture.rglob('*.ts'))}
    if sum(k.startswith('blast/') for k in hashes)!=7 or sum(k.startswith('ranking/') for k in hashes)!=31:raise ValueError('unexpected fixture')
    data=dict(upstream=lib.PIN,native_sha256=start,suites_sha256={k:hashlib.sha256(v).hexdigest() for k,v in inputs.items()},
        harness_sha256={str(p.relative_to(HERE.parent)):h(p) for p in (Path(__file__).resolve(),ast,HERE/'adapter.mjs',HERE.parent/'config_navigation/adapter.mjs',HERE.parent/'portable_bodies/run.py')},
        fixture_sha256=hashes,cases=rows)
    (out/'original.json').write_text(json.dumps(data,indent=2)+'\n')
    assert all(r['reference']['status']=='passed' for r in rows)
    for f in FILES:
        rr=[r for r in rows if r['file']==f+'.test.ts'];print(f,sum(r['native']['status']=='passed' for r in rr),'/',len(rr))
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('binary',type=Path);p.add_argument('out',type=Path)
    a=p.parse_args();a.out.mkdir(parents=True,exist_ok=False);run(a.upstream.resolve(),a.binary.resolve(),a.out.resolve())
