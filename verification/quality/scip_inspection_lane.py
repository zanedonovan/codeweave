"""Exact SCIP source fixture lane; both binaries are copied and bound by the caller."""
import importlib.util
import json
from pathlib import Path
import shutil
import context_archive_lane as CL
import scip_inspection_profiles as SP
HERE=Path(__file__).resolve().parent
V=HERE.parent
spec=importlib.util.spec_from_file_location('scip_inspection_portable_base',V/'portable_bodies/run.py')
base=importlib.util.module_from_spec(spec);spec.loader.exec_module(base)
SETUP=HERE/'scip_inspection_assertions.mjs'

def environment(root,probe=None):
    if root.name not in ('reference','native') or ((probe is None)!=(root.name=='reference')):
        raise ValueError('wrong SCIP inspection environment')
    result={'SCIP_INSPECTION_ASSERTIONS':str(root/SP.COUNT_NAME)}
    if probe is not None:result['CODEWEAVE_SCIP_PROBE']=str(probe)
    return result

def augment(observations,raw,expected):
    return CL.augment(observations,raw,expected)

def lane(work,upstream,exe,port,pinned,*,pattern,expected,profile,probe=None,vitest_runner=None):
    if vitest_runner is None:raise ValueError('SCIP inspection requires authenticated owned Vitest runner')
    spec=SP.profiles()[profile]
    if set(pinned)!=set(spec['sources']) or len(pinned)!=1:raise ValueError('unexpected SCIP source selection')
    file,=pinned
    root=work/('native' if port else 'reference')
    tests=root/'__tests__';tests.mkdir(parents=True)
    (root/'node_modules').symlink_to(upstream/'node_modules')
    if not port:(root/'src').symlink_to(upstream/'src')
    (tests/(file+'.test.ts')).write_bytes(pinned[file])
    if port:
        for target,source in SP.COPIES.items():shutil.copyfile(V/source,root/target)
    shutil.copyfile(SETUP,root/'assertions.mjs')
    bodies=['__tests__/'+file+'.test.ts']
    aliases=[{'find':a,'replacement':str(root/'adapter.mjs')} for a in spec['aliases']] if port else []
    (root/'vitest.config.mjs').write_text('export default '+json.dumps({'resolve':{'alias':aliases},
        'test':{'include':bodies,'setupFiles':['./assertions.mjs'],'testTimeout':45000,'hookTimeout':90000,'cache':False,
                'maxWorkers':1,'minWorkers':1,'fileParallelism':False}}))
    home=root/'home';home.mkdir();temp=root/'temp';temp.mkdir()
    gitconfig=home/'.gitconfig';gitconfig.write_text('[user]\n name=fixture\n email=fixture@localhost\n')
    env=dict(HOME=str(home),TMPDIR=str(temp),XDG_CONFIG_HOME=str(home),XDG_CACHE_HOME=str(home/'cache'),
             VITE_USER_NODE_ENV='test',GIT_CONFIG_GLOBAL=str(gitconfig),GIT_CONFIG_NOSYSTEM='1',
             CODEWEAVE_BODY_BINARY=str(exe),SPANNERCG_KERNEL='0',SPANNERCG_NO_DAEMON='1',
             SPANNERCG_NO_WATCH='1',SPANNERCG_WORKERS='1',NO_COLOR='1',**environment(root,probe if port else None))
    out=root/'result.json'
    r=vitest_runner(['node',upstream/'node_modules/vitest/vitest.mjs','run','--root',root,
                     '--config',root/'vitest.config.mjs','--reporter=json','--outputFile',out,
                     '--testNamePattern',pattern,*bodies],env=env,cwd=root,capture_output=True,timeout=240)
    if not out.exists():raise RuntimeError('SCIP inspection reporter missing')
    rows=base.checked_cases(json.loads(out.read_text()),r.returncode,(r.stderr+r.stdout).decode(errors='replace'),work,len(expected),(file,))
    return augment(rows,CL.read_counts(root/SP.COUNT_NAME),expected)
