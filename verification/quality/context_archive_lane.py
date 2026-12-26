"""Context-only fixture lane; execution must use the authenticated owned runner."""
import importlib.util
import json
import os
from pathlib import Path
import shutil
import stat
from context_archive_profiles import COUNT_NAME

HERE=Path(__file__).resolve().parent
V=HERE.parent
spec=importlib.util.spec_from_file_location('context_portable_base',V/'portable_bodies/run.py')
base=importlib.util.module_from_spec(spec);spec.loader.exec_module(base)
SETUP=V/'task_context/assertions.mjs'
ADAPTER=V/'task_context/adapter.mjs'
COUNT_LIMIT=16_384

def environment(root,mode):
    if mode not in ('default','retained') or root.name not in ('reference','native'):
        raise ValueError('invalid context retention scope')
    return {'CONTEXT_ASSERTIONS':str(root/COUNT_NAME),
            'CONTEXT_RETAIN':'1' if mode=='retained' and root.name=='native' else '0'}

def read_counts(path):
    def identity(st):
        return (st.st_dev,st.st_ino,st.st_mode,st.st_nlink,st.st_size,st.st_mtime_ns,st.st_ctime_ns)
    named=path.lstat()
    with os.fdopen(os.open(path,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK),'rb') as f:
        held=os.fstat(f.fileno())
        if not (stat.S_ISREG(held.st_mode) and held.st_nlink==1 and 0<held.st_size<=COUNT_LIMIT and identity(held)==identity(named)):
            raise ValueError('invalid context recorder file')
        data=f.read(COUNT_LIMIT+1)
        if not (len(data)==held.st_size and identity(os.fstat(f.fileno()))==identity(path.lstat())==identity(named)):
            raise ValueError('changed context recorder file')
        return data

def unique_object(pairs):
    result={}
    for key,value in pairs:
        if key in result:raise ValueError('duplicate context count field')
        result[key]=value
    return result

def counts(raw,expected):
    """Actual recorder titles and assertion calls, including observed zero."""
    if not isinstance(raw,bytes) or not 0<len(raw)<=COUNT_LIMIT or not raw.endswith(b'\n'):
        raise ValueError('missing/incomplete context recorder')
    allowed={r['title']:r['expect_sites'] for r in expected}
    if len(allowed)!=len(expected):raise ValueError('duplicate expected context title')
    out={}
    for line in raw.splitlines():
        r=json.loads(line,object_pairs_hook=unique_object)
        if not (isinstance(r,dict) and set(r)=={'title','calls'} and isinstance(r['title'],str)
                and r['title'] in allowed and r['title'] not in out
                and type(r['calls']) is int and 0<=r['calls']<=allowed[r['title']]):
            raise ValueError('wrong context assertion title/count')
        out[r['title']]=r['calls']
    if set(out)!=set(allowed):raise ValueError('missing context assertion title')
    return out

def augment(observations,raw,expected):
    observed=counts(raw,expected)
    wanted={(r['file'],r['title']) for r in expected}
    if set(observations)!=wanted:raise ValueError('wrong context reporter selection')
    return {k:dict(value,observed_assertion_calls=observed[k[1]],asserted=observed[k[1]]>0)
            for k,value in observations.items()}

def lane(work,upstream,exe,port,pinned,*,pattern,expected,mode='default',vitest_runner=None):
    if vitest_runner is None:raise ValueError('context requires authenticated owned Vitest runner')
    if set(pinned)!= {'context'}:raise ValueError('unexpected context source selection')
    root=work/('native' if port else 'reference')
    tests=root/'__tests__';tests.mkdir(parents=True)
    (root/'node_modules').symlink_to(upstream/'node_modules')
    if not port:(root/'src').symlink_to(upstream/'src')
    (tests/'context.test.ts').write_bytes(pinned['context'])
    adapter=root/'adapter.mjs'
    if port:shutil.copyfile(ADAPTER,adapter)
    shutil.copyfile(SETUP,root/'assertions.mjs')
    bodies=['__tests__/context.test.ts']
    aliases=[{'find':'../src/index','replacement':str(adapter)}] if port else []
    (root/'vitest.config.mjs').write_text('export default '+json.dumps({'resolve':{'alias':aliases},
        'test':{'include':bodies,'setupFiles':['./assertions.mjs'],'testTimeout':45000,'hookTimeout':90000,'cache':False,
                'maxWorkers':1,'minWorkers':1,'fileParallelism':False}}))
    home=root/'home';home.mkdir();temp=root/'temp';temp.mkdir()
    gitconfig=home/'.gitconfig';gitconfig.write_text('[user]\n name=fixture\n email=fixture@localhost\n')
    env=dict(HOME=str(home),TMPDIR=str(temp),XDG_CONFIG_HOME=str(home),XDG_CACHE_HOME=str(home/'cache'),
             VITE_USER_NODE_ENV='test',GIT_CONFIG_GLOBAL=str(gitconfig),GIT_CONFIG_NOSYSTEM='1',
             CODEWEAVE_BODY_BINARY=str(exe),SPANNERCG_KERNEL='0',SPANNERCG_NO_DAEMON='1',
             SPANNERCG_NO_WATCH='1',SPANNERCG_WORKERS='1',NO_COLOR='1',**environment(root,mode))
    out=root/'result.json'
    r=vitest_runner(['node',upstream/'node_modules/vitest/vitest.mjs','run','--root',root,
                     '--config',root/'vitest.config.mjs','--reporter=json','--outputFile',out,
                     '--testNamePattern',pattern,*bodies],env=env,cwd=root,capture_output=True,timeout=240)
    if not out.exists():raise RuntimeError('context reporter missing')
    rows=base.checked_cases(json.loads(out.read_text()),r.returncode,(r.stderr+r.stdout).decode(errors='replace'),work,len(expected),('context',))
    return augment(rows,read_counts(root/COUNT_NAME),expected)
