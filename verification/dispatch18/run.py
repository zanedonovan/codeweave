"""Twenty original complete bodies: real CST SDK and unmodified native rmcp text."""
import json,re,sys,os,tempfile,subprocess,importlib.util
from pathlib import Path
HERE=Path(__file__).resolve().parent
PORT=HERE.parent/'portable_bodies'
s=importlib.util.spec_from_file_location('portable',PORT/'run.py');b=importlib.util.module_from_spec(s);s.loader.exec_module(b)
if __name__=='__main__':
    strict="--strict" in sys.argv[1:]
    up,sdk,cli,output=map(lambda x:Path(x).resolve(),[x for x in sys.argv[1:] if x!="--strict"])
    pinned=b.pinned_tests(up,b.PIN,['dynamic-boundaries'])
    sites=HERE.parent/'file_views/sites.cjs'
    rows=json.loads(subprocess.check_output(['node',sites,up],input=json.dumps({'dynamic-boundaries.test.ts':pinned['dynamic-boundaries'].decode()}).encode()))
    assert [r['line']for r in rows]==[32,42,50,61,66,73,84,92,101,112,125,160,192,215,235,272,287,365,379,394]
    assert sum(x['expect_sites']for x in rows)==58
    os.environ['DYNAMIC_SDK']=str(sdk)
    transport=HERE.parent/'config_navigation/adapter.mjs'
    with tempfile.TemporaryDirectory()as td:
        opts=dict(pattern='.',expected_count=20,adapter_path=HERE/'adapter.mjs',support_modules={'transport.mjs':transport},alias_names=('../src/mcp/dynamic-boundaries','../src/mcp/tools','../src/index'),require_assertions=True)
        a,z=[b.lane(Path(td),up,cli,port,pinned,**opts)for port in [False,True]]
    for r in rows:r.update(reference=a[r['file'],r['title']],rust=z[r['file'],r['title']])
    out=dict(upstream=b.PIN,original_sha256=b.digest(up/'__tests__/dynamic-boundaries.test.ts'),sdk_sha256=b.digest(sdk),cli_sha256=b.digest(cli),sources={str(p.relative_to(HERE.parents[1])):b.digest(p) for p in (HERE/'adapter.mjs',Path(__file__).resolve(),transport,PORT/'run.py',sites)},scope='11 original SDK syntax bodies. Nine original Markdown expectations see real, unchanged native rmcp content; pass on a negative text assertion does not prove a native semantic feature. No post-pin SCIP regression counted here.',cases=rows)
    output.write_text(json.dumps(out,indent=2)+'\n');print({k:[r['line']for r in rows if r[k]['status']!='passed'] for k in ('reference','rust')},flush=True)
    assert all(r['reference']['status']=='passed' for r in rows)
    if strict: assert all(r['rust']['status']=='passed' for r in rows[:11])
