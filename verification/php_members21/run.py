"""Twenty original PHP cases. Eighteen real graph integrations; never imitate JS's confidence API."""
from pathlib import Path
import os,json,sys,tempfile,hashlib,subprocess,re,importlib.util
H=Path(__file__).resolve().parent
def load(name,p):
    x=importlib.util.spec_from_file_location(name,p);m=importlib.util.module_from_spec(x);x.loader.exec_module(m);return m
base=load('php_portable',H.parent/'portable_bodies/run.py');old=load('php_res',H.parent/'resolution_bodies/run.py')
FILES={'php-property-receiver-resolution':[79,91,104,116,132,151,166,180,199,221,240,256,277,290,313],'resolution':[3266,3286,3323,3357],'extraction':[5411]}
def measure(up,cli,probe):
    source=base.pinned_tests(up,base.PIN,FILES);selector=H.parent/'quality/phase16_sites.cjs'; rows=[]
    for stem,ls in FILES.items():
        data=dict(file=stem+'.test.ts',lines=ls,source=source[stem].decode())
        rows+=json.loads(subprocess.check_output(['node',selector,up],input=json.dumps(data).encode()))
    assert len(rows)==20 and sum(r['expect_sites']for r in rows)==40
    native=[r for r in rows if r['file']!='php-property-receiver-resolution.test.ts' or r['line']!=313]
    if probe is None:native=[r for r in native if (r['file'],r['line'])!=('resolution.test.ts',3266)]
    opts=dict(adapter_path=H/'adapter.mjs',alias_names=(*old.ALIASES[:-1],"../src/extraction/languages/c-cpp","../src/extraction/grammars","../src/extraction","../src/utils","../src"),support_modules={'resolution-base.mjs':H.parent/'resolution_bodies/adapter.mjs'},require_assertions=True)
    env=os.environ.get('CODEWEAVE_PHP_PROBE')
    if probe:os.environ['CODEWEAVE_PHP_PROBE']=str(probe)
    try:
        with tempfile.TemporaryDirectory()as d:
            root=Path(d)
            def run(port,sel):
                pat='^(?:'+'|'.join(re.escape(r['title']) for r in sel)+')$'
                return base.lane(root,up,cli,port,source,pattern=pat,expected_count=len(sel),**opts)
            ref=run(False,rows);rust=run(True,native)
    finally:
        if env:os.environ['CODEWEAVE_PHP_PROBE']=env
        else:os.environ.pop('CODEWEAVE_PHP_PROBE',None)
    compared=old.bind(native,{k:v for k,v in ref.items() if k in rust},rust)
    for r in rows:
        key=r['file'],r['title']
        if key not in rust:compared.append(dict(r,reference=dict(ref[key],phase='body_asserted'),rust=None,reason='No corresponding isolated matcher API on this binary'))
    paths=[Path(__file__),H/'adapter.mjs',selector,H.parent/'portable_bodies/run.py',H.parent/'resolution_bodies/run.py',H.parent/'resolution_bodies/adapter.mjs']
    assert all(r['reference']['status']=='passed' for r in compared)
    return dict(upstream=base.PIN,binary_sha256=base.digest(cli),sdk_sha256=base.digest(probe) if probe else None,
        suite_sha256={k+'.test.ts':hashlib.sha256(v).hexdigest()for k,v in source.items()},
        harness_sha256={str(x.relative_to(H.parents[1])):base.digest(x)for x in paths},cases=compared)
if __name__=='__main__':
    up,cli,probe,out=sys.argv[1:];v=measure(Path(up).resolve(),Path(cli).resolve(),None if probe=='-' else Path(probe).resolve());Path(out).write_text(json.dumps(v,indent=2)+'\n');print({k:sum(r[k] is not None and r[k]['status']=='passed' for r in v['cases'])for k in ['reference','rust']},'of',len(v['cases']))
