"""Measure complete, unchanged source cases, not reconstructed assertions."""
from pathlib import Path
import hashlib, importlib.util, json, os, re, subprocess, sys, tempfile
H=Path(__file__).resolve().parent
def load(name,path):
    spec=importlib.util.spec_from_file_location(name,path); m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m
base=load('razor_portable',H.parent/'portable_bodies/run.py')
groups=['Razor / Blazor markup extraction','Chained method-call resolution (C# extension methods)','Directory Exclusion','Git Submodules','Nested gitlink repos (#1031, #1033)','Nested non-submodule git repos']
lines=[6005,6045,6060,6088,6155,6882,6898,6914,6932,6946,6970,7038,7064,7094,7113,7142,7166,7197,7234,7258,7279,7296]
def run(up,cli):
    data=base.pinned_tests(up,base.PIN,['extraction'])
    selector=H.parent/'extended_bodies/select.cjs'
    rows=json.loads(subprocess.check_output(['node',selector,up],input=json.dumps({'extraction.test.ts':{'source':data['extraction'].decode(),'groups':groups}}).encode()))
    assert [r['line'] for r in rows]==lines and sum(r['expect_sites']for r in rows)==62
    opts=dict(adapter_path=H/'adapter.mjs',alias_names=('../src/extraction/languages/c-cpp','../src/extraction/grammars','../src/extraction','../src/utils','../src'),support_modules={'scope-base.mjs':H.parent/'sync_workspace/adapter.mjs','resolution-base.mjs':H.parent/'resolution_bodies/adapter.mjs','php-base.mjs':H.parent/'php_members21/adapter.mjs'},require_assertions=True,pattern='^(?:'+'|'.join(re.escape(r['title']) for r in rows)+')$',expected_count=22)
    with tempfile.TemporaryDirectory() as t:
        ref=base.lane(Path(t),up,cli,False,data,**opts);native=base.lane(Path(t),up,cli,True,data,**opts)
    for row in rows:
        key=(row['file'],row['title']);row['reference']=ref[key];row['rust']=native[key]
    assert all(r['reference']['status']=='passed' for r in rows)
    return dict(upstream=base.PIN,binary_sha256=base.digest(cli),original_sha256=hashlib.sha256(data['extraction']).hexdigest(),harness_sha256={str(x.relative_to(H.parents[1])):base.digest(x) for x in [Path(__file__),opts['adapter_path'],selector,H.parent/'portable_bodies/run.py',*opts['support_modules'].values()]},cases=rows)
if __name__=='__main__':
    up,cli,out=map(lambda x:Path(x).resolve(),sys.argv[1:]);v=run(up,cli);out.write_text(json.dumps(v,indent=2)+'\n');print({lane:sum(r[lane]['status']=='passed'for r in v['cases'])for lane in ('reference','rust')},[(r['line'],r['rust'])for r in v['cases']if r['rust']['status']!='passed'])
