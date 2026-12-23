"""One complete original group. Real source files/dirs and actual graph; context predicates remain predicates."""
import hashlib,importlib.util,json,os,shutil,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
def load(k,p):
    spec=importlib.util.spec_from_file_location(k,p);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m
base=load('cpp_orig',H.parent/'portable_bodies/run.py');old=load('cpp_res',H.parent/'resolution_bodies/run.py')
LINES=[2871,2893,2916,2938,2961,2985,3005,3029,3052,3083,3115,3145,3171]
def measure(up,exe,sdk):
    src=base.pinned_tests(up,base.PIN,['resolution']);sites=H/'sites.cjs'
    rows=json.loads(subprocess.check_output(['node',sites,up],input=src['resolution']))
    assert [r['line']for r in rows]==LINES and sum(r['expect_sites']for r in rows)==25
    with tempfile.TemporaryDirectory() as td:
        w=Path(td);cli=w/'codeweave';helper=w/'inspect';shutil.copy2(exe,cli);shutil.copy2(sdk,helper)
        orig=os.environ.get('CODEWEAVE_CPP_SDK');os.environ['CODEWEAVE_CPP_SDK']=str(helper)
        try:
            opts=dict(pattern='^Resolution Module C/C\\+\\+ Import Resolution ',require_assertions=True,expected_count=13,adapter_path=H/'adapter.mjs',alias_names=old.ALIASES,support_modules={'resolution-base.mjs':H.parent/'resolution_bodies/adapter.mjs'})
            a=base.lane(w,up,cli,False,src,**opts);b=base.lane(w,up,cli,True,src,**opts)
        finally:
            if orig is None:del os.environ['CODEWEAVE_CPP_SDK']
            else:os.environ['CODEWEAVE_CPP_SDK']=orig
        assert src==base.pinned_tests(up,base.PIN,['resolution'])
        return dict(upstream=base.PIN,suite_sha256=hashlib.sha256(src['resolution']).hexdigest(),cli_sha256=base.digest(cli),sdk_sha256=base.digest(helper),scope='Eight explicit-inventory predicates; one source AST; three filesystem inspection cases; one actual public CLI index and SQLite graph case.',sources={str(p.relative_to(H.parents[1])):base.digest(p) for p in (Path(__file__),sites,H/'adapter.mjs',H.parent/'resolution_bodies/adapter.mjs',H.parent/'resolution_bodies/run.py',H.parent/'portable_bodies/run.py')},cases=old.bind(rows,a,b))
if __name__=='__main__':
    up,cli,sdk,out=(Path(s).resolve() for s in sys.argv[1:]);d=measure(up,cli,sdk);out.write_text(json.dumps(d,indent=2)+'\n')
    print({k:sum(r[k]['status']=='passed' for r in d['cases']) for k in ('reference','rust')});assert all(r['reference']['status']=='passed' for r in d['cases'])
