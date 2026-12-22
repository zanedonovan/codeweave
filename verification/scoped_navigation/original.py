"""Unmodified upstream file and same-name assertions; record typed JSON/Markdown differences."""
import argparse,hashlib,importlib.util,json,os,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
def h(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
ss=importlib.util.spec_from_file_location('lane',HERE.parent/'portable_bodies/run.py')
lib=importlib.util.module_from_spec(ss);ss.loader.exec_module(lib)
FILES=['mcp-files-path-normalization','same-name-disambiguation']
def run(up,cli,out):
    inputs=lib.pinned_tests(up,lib.PIN,FILES);before=h(cli)
    with tempfile.TemporaryDirectory() as w:
        raw=lib.lane(Path(w),up,cli,False,inputs,pattern='.',expected_count=19,require_assertions=True)
        fixture=out/'literal-fixture';fixture.mkdir();os.environ['CODEWEAVE_NAV_CAPTURE']=str(fixture.resolve())
        try:
            native=lib.lane(Path(w),up,cli,True,inputs,pattern='.',expected_count=19,require_assertions=True,
                alias_names=('../src/extraction/grammars','../src/mcp/tools','../src/index','../src'),adapter_path=HERE/'adapter.mjs',
                support_modules={'native_stdio.mjs':HERE.parent/'config_navigation/adapter.mjs'})
        finally:del os.environ['CODEWEAVE_NAV_CAPTURE']
    if before!=h(cli) or len(raw)!=19 or set(raw)!=set(native): raise ValueError('subject or inventory changed')
    sites=json.loads(subprocess.check_output(['node',HERE/'sites.cjs',up],input=json.dumps({n+'.test.ts':s.decode() for n,s in inputs.items()}).encode()))
    si={(r['file'],r['title']):r for r in sites}
    if len(si)!=len(sites) or set(si)!=set(raw):raise ValueError('incomplete declaration identities')
    rows=[dict(**si[k],reference=raw[k],native=native[k]) for k in sorted(raw)]
    data=dict(upstream=lib.PIN,native_sha256=before,suites_sha256={k:hashlib.sha256(v).hexdigest() for k,v in inputs.items()},
        harness_sha256={str(p.relative_to(HERE.parent)):h(p) for p in (Path(__file__).resolve(),HERE/'sites.cjs',HERE/'adapter.mjs',HERE.parent/'config_navigation/adapter.mjs',HERE.parent/'portable_bodies/run.py')},
        sdk_transport_sha256=h(HERE.parent/'config_navigation/adapter.mjs'),fixture_sha256={str(p.relative_to(fixture)):h(p) for p in sorted(fixture.rglob('*.ts'))},
        scope='Original Vitest expectations, reference ToolHandler vs real native MCP output. Node and incoming-edge API use read-only native graph rows. Six same-name assertions include Markdown rendering and a widening fallback not promised by the native API.',cases=rows)
    (out/'original.json').write_text(json.dumps(data,indent=2)+'\n')
    for f in FILES:
        rr=[r for r in rows if r['file']==f+'.test.ts'];print(f,sum(r['reference']['status']=='passed' for r in rr),sum(r['native']['status']=='passed' for r in rr),len(rr))
    assert all(r['reference']['status']=='passed' for r in rows)
    assert all(r['native']['status']=='passed' for r in rows if r['file']==FILES[0]+'.test.ts')
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('binary',type=Path);p.add_argument('out',type=Path)
    a=p.parse_args();a.out.mkdir(parents=True,exist_ok=False);run(a.upstream.resolve(),a.binary.resolve(),a.out.resolve())
