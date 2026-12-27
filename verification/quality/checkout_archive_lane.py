"""Original checkout role: private temp roots, local Git only, owned Vitest."""
import importlib.util
import json
from pathlib import Path
import shutil
import context_archive_lane as CL
import checkout_archive_profiles as CP
import worktree_session_receipt as WT
HERE=Path(__file__).resolve().parent
V=HERE.parent
spec=importlib.util.spec_from_file_location('checkout_portable_base',V/'portable_bodies/run.py')
base=importlib.util.module_from_spec(spec);spec.loader.exec_module(base)
SETUP=HERE/'checkout_archive_assertions.mjs'
WORKTREE_SETUP=HERE/'worktree_archive_assertions.mjs'
GIT_CONFIG=b'[user]\n name=fixture\n email=fixture@localhost\n'
# Git commit, clone, submodule and worktree fixtures may start detached
# automatic housekeeping. Keep maintenance enabled, but require foreground
# completion in the directory-scope and worktree roles for an owned drain.
FOREGROUND_GIT_CONFIG=GIT_CONFIG+b'[gc]\n autoDetach=false\n[maintenance]\n autoDetach=false\n'

def git_config(foreground=False):
    return FOREGROUND_GIT_CONFIG if foreground else GIT_CONFIG

def environment(root,worktree=False,publication_role=None):
    if root.name not in ('reference','native'):raise ValueError('wrong checkout lane root')
    result={'CHECKOUT_ASSERTIONS':str(root/CP.COUNT_NAME),'GIT_ALLOW_PROTOCOL':'file','GIT_TERMINAL_PROMPT':'0',
            'GIT_CONFIG_GLOBAL':str(root/'home/.gitconfig'),'GIT_CONFIG_NOSYSTEM':'1',
            'HOME':str(root/'home'),'TMPDIR':str(root/'temp')}
    if worktree and root.name=='native':result['WORKTREE_SESSION_LOG']=str(root/WT.SESSION_LOG)
    if publication_role is not None:
        if publication_role not in {r[0] for r in CP.PUBLICATION_PROFILES}:raise ValueError("unrecognized publication role")
        result["P238_PROFILE"]=publication_role
    return result

def refusal_reason(messages):
    """Classify unavailable checkout evidence from all actual reporter messages.

    An original not.toThrow matcher can catch adapter/spawn/CLI failures;
    positive calls and an original matcher frame are insufficient in that case.
    """
    if not isinstance(messages,list) or not all(isinstance(m,str) for m in messages):
        raise ValueError('invalid checkout failure message inventory')
    if any(marker in m for m in messages for marker in ('BROKEN_CHECKOUT_TRANSPORT','UNSUPPORTED_CHECKOUT_DIRECTORY_EXPORT')):
        return 'checkout transport unavailable or invariant refused'
    if any('UNSUPPORTED_WORKTREE_LIVE_REBIND' in m for m in messages):
        return WT.LIVE_REBIND
    if any('CHECKOUT_CLI_NONZERO' in m for m in messages):
        return 'checkout CLI nonzero exit; product disposition unqualified'
    return None

def hook_count(row):
    # Independently verified by the pinned AST audit of sync.test.ts:
    # these three original beforeEach hooks execute one assertion at L580.
    return int(row['file']=='sync.test.ts' and row['line'] in CP.HOOK_ASSERTION_LINES)

def augment(observations,raw,expected):
    ceilings=[dict(r,expect_sites=r['expect_sites']+hook_count(r)) for r in expected]
    rows=CL.augment(observations,raw,ceilings)
    hooks={(r['file'],r['title']):hook_count(r) for r in expected}
    # Count actual calls, not fabricated zero assertions. A failing hook may
    # consume the only recorded call; it cannot establish a test-body result.
    return {k:dict(row,observed_body_assertion_calls=max(0,row['observed_assertion_calls']-hooks[k]),
                   asserted=row['observed_assertion_calls']>hooks[k]) for k,row in rows.items()}

def lane(work,upstream,exe,port,pinned,*,pattern,expected,profile,vitest_runner=None):
    if vitest_runner is None:raise ValueError('checkout requires authenticated owned Vitest runner')
    spec=CP.profiles()[profile]
    if set(pinned)!=set(spec['sources']):raise ValueError('unexpected checkout source selection')
    root=work/('native' if port else 'reference')
    tests=root/'__tests__';tests.mkdir(parents=True)
    (root/'node_modules').symlink_to(upstream/'node_modules')
    if not port:(root/'src').symlink_to(upstream/'src')
    for f,raw in pinned.items():
        path=tests/(f+'.test.ts')
        path.parent.mkdir(parents=True,exist_ok=True);path.write_bytes(raw)
    if spec.get('requires_reference_build'):
        shutil.copyfile(upstream/'package.json',root/'package.json')
        if port:
            (root/'dist/bin').mkdir(parents=True)
            (root/'dist/bin/package.json').write_bytes(b'{"type":"commonjs"}')
            shutil.copyfile(V/spec['launcher'],root/'dist/bin/codegraph.js')
        else:(root/'dist').symlink_to(upstream/'dist')
    if port:
        for target,source in spec['copies'].items():shutil.copyfile(V/source,root/target)
    worktree=profile==CP.WORKTREE_NAME
    shutil.copyfile(WORKTREE_SETUP if worktree else SETUP,root/'assertions.mjs')
    bodies=['__tests__/'+f+'.test.ts' for f in spec['sources']]
    aliases=[{'find':a,'replacement':str(root/'adapter.mjs')} for a in spec['aliases']] if port else []
    (root/'vitest.config.mjs').write_text('export default '+json.dumps({'resolve':{'alias':aliases},
        'test':{'include':bodies,'setupFiles':['./assertions.mjs'],'testTimeout':45000,'hookTimeout':90000,'cache':False,
                'maxWorkers':1,'minWorkers':1,'fileParallelism':False}}))
    home=root/'home';home.mkdir();temp=root/'temp';temp.mkdir()
    gitconfig=home/'.gitconfig';gitconfig.write_bytes(git_config(profile in (CP.SCOPE_NAME,CP.WORKTREE_NAME)))
    env=dict(XDG_CONFIG_HOME=str(home),XDG_CACHE_HOME=str(home/'cache'),
             VITE_USER_NODE_ENV='test',CODEWEAVE_BODY_BINARY=str(exe),SPANNERCG_KERNEL='0',
             SPANNERCG_NO_DAEMON='1',SPANNERCG_NO_WATCH='1',SPANNERCG_WORKERS='1',NO_COLOR='1',**environment(root,worktree,spec.get("publication_role")))
    out=root/'result.json'
    r=vitest_runner(['node',upstream/'node_modules/vitest/vitest.mjs','run','--root',root,
                     '--config',root/'vitest.config.mjs','--reporter=json','--outputFile',out,
                     '--testNamePattern',pattern,*bodies],env=env,cwd=root,capture_output=True,timeout=240)
    if not out.exists():raise RuntimeError('checkout reporter missing')
    rows=base.checked_cases(json.loads(out.read_text()),r.returncode,(r.stderr+r.stdout).decode(errors='replace'),work,len(expected),tuple(spec['sources']),suite_root=tests if spec.get('exact_nested_paths') else None)
    return augment(rows,CL.read_counts(root/CP.COUNT_NAME),expected)
