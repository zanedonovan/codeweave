#!/usr/bin/env python3
"""Measure workspace-local Rust line/branch/function/region coverage using rustc and its matching LLVM.
Two commands: 'run' builds/runs tests at the requested checkout; 'summarize' reads an existing run.
Never modify production files. Use an empty disposable work directory. All omitted files are reported."""
import argparse,collections,ctypes,hashlib,json,os,re,signal,stat,subprocess,sys,tempfile,time
from pathlib import Path
import importlib.util
_portal_spec=importlib.util.spec_from_file_location('coverage_portal_contracts',Path(__file__).with_name('coverage_portal_controls.py'))
PORTAL=importlib.util.module_from_spec(_portal_spec)
_portal_spec.loader.exec_module(PORTAL)
_cli_spec=importlib.util.spec_from_file_location('coverage_cli_entrypoint_contracts',Path(__file__).with_name('coverage_cli_entrypoints.py'))
CLI_ENTRYPOINTS=importlib.util.module_from_spec(_cli_spec)
_cli_spec.loader.exec_module(CLI_ENTRYPOINTS)
KEYS=['lines','branches','regions','functions']
WRAPPER='''#!/bin/sh
compiler=$1; shift
exec "$compiler" "$@" -C instrument-coverage -C link-dead-code -Z coverage-options=branch
'''
def cmd(*args,**kw):return subprocess.check_output(args,text=True,**kw).strip()
def llvm_dir():
    info=cmd('rustc','-vV');host=next(x.split(': ',1)[1] for x in info.splitlines() if x.startswith('host: '))
    return Path(cmd('rustc','--print','sysroot'))/'lib/rustlib'/host/'bin'
def host_scope():
    info=cmd('rustc','-vV')
    host=next(x.split(': ',1)[1] for x in info.splitlines() if x.startswith('host: '))
    cfg=cmd('rustc','--print','cfg','--target',host).splitlines()
    return {'host':host,'target':host,'rustc_cfg':sorted(cfg),
            'cargo_argv':['cargo','test','--workspace','--locked','--target',host,'--message-format=json']}

# Never upload the raw Cargo stream: a panic or test output may carry sensitive
# values. Keep a bounded, structured failure diagnostic of libtest facts only.
FAILURE_TAIL_BYTES = 256 * 1024
FAILURE_ITEMS = 64
TEST_NAME = r"[A-Za-z0-9_]+(?:::[A-Za-z0-9_]+)*"
# Fixed public repository identifiers, not merely syntax-valid log text.
# Unknown identifiers remain count-only until a new explicit review adds them.
KNOWN_FAILURE_TEST_FILES = {
    **{
        "git_hook_binding::" + name: "crates/cli/tests/lifecycle/git_hook_binding.rs"
        for name in (
            "explicit_git_hook_subset_and_refused_options_never_change_local_state",
            "exact_git_hook_binding_refuses_other_repo_root_and_remapped_checkout_then_recovers",
            "actual_scip_overlay_blocks_install_and_existing_hook_refresh_but_allows_removal",
            "installed_git_hooks_refuse_shared_worktree_events_without_breaking_git_then_recover",
            "git_hook_profile_capture_preserves_selected_leaf_and_leaves_decoys_visible_to_git",
        )
    },
    **{
        name: "crates/cli/tests/lifecycle.rs"
        for name in (
            "config_dry_run_atomic_idempotent_roundtrip_and_collisions",
            "codex_toml_comments_survive_and_modified_entries_not_removed",
            "immutable_commit_uses_git_object_bytes_dirty_is_never_an_immutable_pin",
            "daemon_single_writer_real_events_failure_graceful_stop_and_restart",
            "linked_worktree_git_commit_works_but_an_unverified_gitdir_pointer_is_rejected",
            "watcher_restarts_with_bad_config_preserves_snapshot_then_recovers_and_honors_sigint",
            "project_config_refuses_bad_types_alias_and_private_values_without_opening_archive",
        )
    },
}
FAILURE_CLASSES = {
    "git-worktree-not-clean": "contains modified or untracked files",
    "timeout": "test timed out",
    "disk-full": "No space left on device",
}


def cargo_failure_diagnostic(build, returncode):
    if not isinstance(returncode, int) or returncode == 0:
        raise ValueError("failure diagnostic requires nonzero Cargo status")
    with build.open("rb") as stream:
        size = os.fstat(stream.fileno()).st_size
        skipped = max(0, size - FAILURE_TAIL_BYTES)
        stream.seek(skipped)
        data = stream.read(FAILURE_TAIL_BYTES)
    if skipped:
        # The first line may be a partial record.
        data = data.partition(b"\n")[2]
    items = {"failed_tests": [], "panic_locations": [], "failure_classes": [], "test_result": []}
    overflow = False
    unknown = 0

    def add(key, value):
        nonlocal overflow
        if value not in items[key]:
            if len(items[key]) >= FAILURE_ITEMS:
                overflow = True
            else:
                items[key].append(value)

    for line in data.decode("utf-8", errors="replace").splitlines():
        # Bound each retained field and only permit exact libtest name syntax.
        for expression in (rf"test ({TEST_NAME}) \.\.\. FAILED", rf"---- ({TEST_NAME}) stdout ----"):
            match = re.fullmatch(expression, line)
            if match:
                if match[1] in KNOWN_FAILURE_TEST_FILES:
                    add("failed_tests", match[1])
                else:
                    unknown += 1
        match = re.fullmatch(
            rf"thread '({TEST_NAME})'(?: \(\d+\))? panicked at "
            r"(crates/[A-Za-z0-9_./-]{1,200}\.rs):(\d{1,8}):(\d{1,8}):",
            line,
        )
        if match:
            if KNOWN_FAILURE_TEST_FILES.get(match[1]) == match[2]:
                add("panic_locations", {"test": match[1], "file": KNOWN_FAILURE_TEST_FILES[match[1]], "line": int(match[3]), "column": int(match[4])})
            else:
                unknown += 1
        match = re.fullmatch(
            r"test result: FAILED\. (\d{1,8}) passed; (\d{1,8}) failed; (\d{1,8}) ignored;"
            r" (\d{1,8}) measured; (\d{1,8}) filtered out; finished in [0-9.]+s", line,
        )
        if match:
            add("test_result", dict(zip(("passed", "failed", "ignored", "measured", "filtered_out"), map(int, match.groups()))))
        for label, literal in FAILURE_CLASSES.items():
            if literal in line:
                add("failure_classes", label)
    return {
        "cargo_actual_rc": returncode,
        "build_log_bytes": size,
        "build_log_sha256": digest(build),
        "tail_truncated": bool(skipped),
        "item_limit_reached": overflow,
        "unknown_failure_records": unknown,
        **items,
    }


def run(root,work):
    work.mkdir(parents=True,exist_ok=False);(work/'profiles').mkdir()
    wrapper=work/'instrument-rust';wrapper.write_text(WRAPPER);wrapper.chmod(0o700)
    env=dict(os.environ,CARGO_TARGET_DIR=str(work/'target'),CARGO_INCREMENTAL='0',CARGO_BUILD_JOBS='1',RUSTC_WORKSPACE_WRAPPER=str(wrapper),LLVM_PROFILE_FILE=str(work/'profiles/%m-%p.profraw'),RUSTC_BOOTSTRAP='1',CARGO_PROFILE_DEV_DEBUG='1',CARGO_PROFILE_TEST_DEBUG='1')
    scope=host_scope()
    build = work/'build.jsonl'
    try:
        with build.open('w') as log:
            subprocess.run(scope['cargo_argv'],cwd=root,stdout=log,check=True,env=env)
    except subprocess.CalledProcessError as failure:
        try:
            report = cargo_failure_diagnostic(build, failure.returncode)
            (work/'cargo-failure-diagnostic.json').write_text(json.dumps(report, indent=2)+'\n')
        except OSError:
            # Keep the actual original Cargo failure if evidence cannot be written.
            print("Unable to preserve bounded Cargo failure diagnostic", file=sys.stderr)
        raise
    if host_scope()!=scope:
        raise RuntimeError('Rust target facts changed during coverage build')
    controls=operational_controls(root,work)
    if any(row.get('owned_drain') is not True for row in controls['controls']):
        raise RuntimeError('operational control process drain is unproved; profiles cannot be merged safely')
    return scope,controls

def workspace_artifacts(root,build):
    executables=set()
    for line in build.read_text().splitlines():
        if not line.startswith('{'):continue
        row=json.loads(line)
        if row.get('reason')!='compiler-artifact':continue
        manifest=Path(row.get('manifest_path','')).resolve()
        if not manifest.is_relative_to(root/'crates'):continue
        candidates=[]
        if row.get('executable'):
            candidates.append(row['executable'])
        if 'custom-build' in row.get('target',{}).get('kind',[]):
            files=[Path(p) for p in row.get('filenames',[])]
            if not files or any(not p.is_file() for p in files):
                raise RuntimeError(f'missing workspace build-script artifact: {manifest}')
            scripts=[str(p) for p in files if os.access(p,os.X_OK)]
            if not scripts:
                raise RuntimeError(f'no executable workspace build-script artifact: {manifest}')
            candidates.extend(scripts)
        for e in candidates:
            if not Path(e).is_file():
                raise RuntimeError(f'missing workspace executable artifact: {e}')
            executables.add(e)
    if not executables:raise RuntimeError('no workspace instrumented executables found')
    return sorted(executables)

def ordinary_cli(root,build):
    candidates=[]
    for line in build.read_text().splitlines():
        if not line.startswith('{'):continue
        row=json.loads(line)
        target=row.get('target',{})
        if (row.get('reason')=='compiler-artifact'
                and row.get('manifest_path')==str(root/'crates/cli/Cargo.toml')
                and target.get('name')=='codeweave' and target.get('kind')==['bin']
                and target.get('src_path')==str(root/'crates/cli/src/bin/codeweave.rs')
                and row.get('profile',{}).get('test') is False):
            candidates.append(Path(row['executable']))
    if len(candidates)!=1 or not candidates[0].is_file():
        raise RuntimeError('no unique ordinary instrumented workspace CLI')
    exe=candidates[0].resolve()
    if str(candidates[0]) not in workspace_artifacts(root,build):
        raise RuntimeError('ordinary CLI is not in the coverage object roster')
    return exe

def digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f,'sha256').hexdigest()

def require_childless():
    """Kernel child census, not process-group membership."""
    try:
        pid,_=os.waitpid(-1,os.WNOHANG)
    except ChildProcessError:
        return
    raise RuntimeError(f'unexpected owned child before control: {pid}')

def enter_subreaper():
    # The existing hosted coverage job runs on Ubuntu. Do not silently use
    # weaker ownership on another host, including an otherwise supported Mac.
    require_childless()
    if not sys.platform.startswith('linux') or not hasattr(os,'pidfd_open') or not hasattr(signal,'pidfd_send_signal'):
        raise RuntimeError('operational coverage requires Linux subreaper and pidfd support')
    fd=os.pidfd_open(os.getpid(),0)
    os.close(fd)
    libc=ctypes.CDLL(None,use_errno=True)
    enabled=ctypes.c_int()
    if libc.prctl(36,1,0,0,0)!=0 or libc.prctl(37,ctypes.byref(enabled),0,0,0)!=0 or enabled.value!=1:
        raise RuntimeError('cannot establish Linux child subreaper')
    require_childless()

def child_identity(pid):
    # The start tick and direct parent are checked on both sides of pidfd_open.
    # An unreaped direct child cannot have its PID reused.
    raw=Path(f'/proc/{pid}/stat').read_text()
    head,tail=raw.rsplit(') ',1)
    fields=tail.split()
    if int(head.split(' ',1)[0])!=pid or int(fields[1])!=os.getpid():
        raise RuntimeError('process is not an owned direct child')
    return {'pid':pid,'start_ticks':int(fields[19]),'parent_pid':os.getpid()}

def direct_child_pids():
    pids=set()
    for task in Path('/proc/self/task').iterdir():
        if task.name.isdecimal():
            try:
                pids.update(int(x) for x in (task/'children').read_text().split())
            except FileNotFoundError:
                continue
    return sorted(pids)

def child_pidfd(pid):
    before=child_identity(pid)
    fd=os.pidfd_open(pid,0)
    try:
        if child_identity(pid)!=before:
            raise RuntimeError('owned child identity changed while opening pidfd')
    except BaseException:
        os.close(fd)
        raise
    return before,fd

def kill_pidfd(fd):
    # No numeric PID or PGID signaling. A live, owned pidfd is the only signal
    # authority; callers never signal after the corresponding child is reaped.
    try:
        signal.pidfd_send_signal(fd,signal.SIGKILL,None,0)
    except ProcessLookupError:
        pass

def drain_adopted(timeout=10):
    """After reaping the Popen leader, drain all children adopted by subreaper."""
    deadline=time.monotonic()+timeout
    seen={}
    while True:
        try:
            while True:
                pid,status=os.waitpid(-1,os.WNOHANG)
                if pid==0:break
                row=seen.setdefault(pid,{'pid':pid})
                row.update(raw_wait_status=status,exit_code=os.waitstatus_to_exitcode(status))
        except ChildProcessError:
            # ECHILD is the authoritative no-descendant result once the exact
            # leader is reaped. An escaped process group does not bypass this.
            return True,list(seen.values())
        if time.monotonic()>=deadline:
            return False,list(seen.values())
        for pid in direct_child_pids():
            identity,fd=child_pidfd(pid)
            try:
                row=seen.setdefault(pid,identity)
                if 'start_ticks' in row and row['start_ticks']!=identity['start_ticks']:
                    raise RuntimeError('adopted child identity changed')
                # No wait occurs between opening this pidfd and signaling; the
                # only reaper here is this single-threaded supervisor.
                if not row.get('signal_sent'):
                    kill_pidfd(fd)
                    row['signal_sent']=True
            finally:
                os.close(fd)
        time.sleep(.02)

def bounded_control(argv,cwd,env,stdout,stderr,timeout):
    require_childless()
    timed_out=False
    leader=None
    with stdout.open('xb') as out,stderr.open('xb') as err:
        proc=subprocess.Popen(argv,cwd=cwd,env=env,stdout=out,stderr=err,start_new_session=True)
        fd=None
        try:
            try:
                leader,fd=child_pidfd(proc.pid)
            except BaseException:
                proc.wait(timeout=10)
                raise
            try:
                proc.wait(timeout=timeout)
            except subprocess.TimeoutExpired:
                timed_out=True
                # Popen.wait timed out; its leader has not been reaped.
                kill_pidfd(fd)
                proc.wait(timeout=10)
        finally:
            # If a wait failed, do not signal a previously reaped leader. The
            # still-open pidfd (if any) owns only this exact live/unreaped task.
            try:
                if proc.returncode is None and fd is not None:
                    kill_pidfd(fd)
                    proc.wait(timeout=10)
            finally:
                if fd is not None:
                    os.close(fd)
    if proc.returncode is None or leader is None:
        raise RuntimeError('leader reaping or identity is unproved')
    drained,adopted=drain_adopted()
    return {'actual_rc':proc.returncode,'timed_out':timed_out,
            'leader_identity':leader,'ownership_verified':True,
            'adopted':adopted,'owned_drain':drained}

def tracked_digest(root,relative):
    script=root/relative
    if script.is_symlink() or not script.is_file():
        raise RuntimeError(f'not an ordinary tracked control input: {relative}')
    blob=subprocess.check_output(['git','-C',str(root),'cat-file','blob','HEAD:'+relative],timeout=30)
    actual=digest(script)
    if hashlib.sha256(blob).hexdigest()!=actual:
        raise RuntimeError(f'control input differs from tracked candidate: {relative}')
    return actual

# Fixed existing public cohorts. Do not select controls by discovery or accept
# a smaller success count when a reviewed check disappears.
OPERATIONAL_SPECS={
    'git-hooks':('verification/git_hooks28/controls.py',True,360,'observations',11,()),
    'refresh-client':('verification/refresh_client/public.py',False,240,'checks',69,()),
    'daemon-control':('verification/daemon_control29/controls.py',True,360,'observations',14,('verification/mcp_scope/ordered.py',)),
    'watch-health':('verification/watch_health30/public.py',True,360,'observations',7,('verification/mcp_scope/ordered.py',)),
    'watch-alias':('verification/watch_alias27/controls.py',True,360,'observations',5,()),
    'portal-navigation':('verification/portal_navigation/public.py',False,600,'checks',83,('verification/quality/public_mcp.py',)),
    'symbol-uses':('verification/symbol_uses/public.py',False,600,'checks',40,('verification/quality/public_mcp.py',)),
    'cli-entrypoints':(CLI_ENTRYPOINTS.DRIVER,False,600,'checks',50,CLI_ENTRYPOINTS.SUPPORT),

}
WATCH_OBSERVATIONS={
    'watch-health':frozenset((
        'real_daemon_subscribed_after_fenced_full',
        'unrelated_repo_and_ordinary_stdio_do_not_receive_watched_receipt',
        'publication_error_does_not_invent_backend_fault',
        'failed_publication_preserves_pinned_and_fresh_graphs',
        'real_queued_repair_and_subscription_remain_distinct',
        'repaired_graph_agrees_with_independent_full_index',
        'actual_owner_stop_after_watch_activity',
    )),
    'watch-alias':frozenset((
        'new_alias_without_inroot_notification_remains_unobserved',
        'full_fallback_sql_abort_old_and_fresh_reader_then_queued_repair',
        'unlink_restores_scoped_and_unselected_dirty_source_not_read',
        'manual_selected_scope_and_strict_full_default_preserved',
        'outside_symlink_and_linked_config_remain_refused',
    )),
}

def read_operational_receipt(path):
    def identity(m):
        return (m.st_dev,m.st_ino,m.st_mode,m.st_nlink,m.st_size,m.st_mtime_ns,m.st_ctime_ns)
    # Bind the digest to the exact parsed bytes of one ordinary completed
    # receipt, not a later reopening of a replaceable filename.
    initial=path.lstat()
    if not stat.S_ISREG(initial.st_mode) or initial.st_nlink!=1 or not 0<initial.st_size<=64*1024:
        raise ValueError('unsafe or oversized operational receipt')
    fd=os.open(path,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK)
    with os.fdopen(fd,'rb') as stream:
        if identity(os.fstat(stream.fileno()))!=identity(initial):
            raise ValueError('operational receipt changed before read')
        raw=stream.read(64*1024+1)
        if (len(raw)!=initial.st_size or identity(os.fstat(stream.fileno()))!=identity(initial)
                or identity(path.lstat())!=identity(initial)):
            raise ValueError('operational receipt changed during read')
    def unique(pairs):
        values={}
        for name,value in pairs:
            if name in values:
                raise ValueError('duplicate operational receipt field')
            values[name]=value
        return values
    return json.loads(raw,object_pairs_hook=unique),hashlib.sha256(raw).hexdigest()


def operational_receipt(label,doc,sha,input_sha):
    relative,_,_,field,expected,support=OPERATIONAL_SPECS[label]
    if label in PORTAL.PROCESS_COUNTS:
        return PORTAL.validate(label,doc,sha,input_sha,relative,support[0])
    if label == CLI_ENTRYPOINTS.LABEL:
        return CLI_ENTRYPOINTS.validate(doc,sha,input_sha)
    if not isinstance(doc,dict):
        raise ValueError('invalid operational receipt')
    if label in WATCH_OBSERVATIONS:
        fields={'binary_sha256','driver_sha256','observations'}
        if support:
            fields.update(('transport_sha256','scope'))
        if set(doc)!=fields or support and not isinstance(doc['scope'],str):
            raise ValueError('unexpected watcher operational receipt shape')
    evidence=doc.get(field)
    valid=(isinstance(evidence,dict) and bool(evidence) and all(v is True for v in evidence.values())
           if field=='observations' else isinstance(evidence,list) and bool(evidence)
           and all(isinstance(v,str) and v for v in evidence) and len(set(evidence))==len(evidence))
    valid=valid and len(evidence)==expected
    if label in WATCH_OBSERVATIONS:
        valid=valid and set(evidence)==WATCH_OBSERVATIONS[label]
    # The previous public refresh driver uses runner_sha256; the others
    # name their own source driver. Both MCP drivers bind the same support file.
    key='runner_sha256' if label=='refresh-client' else 'driver_sha256'
    receipt_inputs=(doc.get(key)==input_sha[relative]
                    and (not support or doc.get('transport_sha256')==input_sha[support[0]]))
    result=dict(assertions=len(evidence) if valid else 0,
                receipt_binary_matches=doc.get('binary_sha256')==sha,
                receipt_sources_match=receipt_inputs)
    if label in WATCH_OBSERVATIONS:
        result['observation_names']=sorted(evidence) if valid else []
    return result

def operational_controls(root,work):
    # These are the already reviewed public synthetic controls, not provider
    # tasks or original parity receipts. Only direct profiles actually emitted
    # into the same owned profile directory can contribute counters.
    enter_subreaper()
    exe=ordinary_cli(root,work/'build.jsonl')
    sha=digest(exe)
    out=work/'operational-controls';out.mkdir()
    profiles=work/'profiles'
    home=out/'home';home.mkdir()
    scratch=out/'tmp';scratch.mkdir()
    rows=[]
    for label,(relative,named_args,timeout,_field,expected,support) in OPERATIONAL_SPECS.items():
        require_childless()
        script=root/relative
        inputs=[relative,*support]
        input_sha={path:tracked_digest(root,path) for path in inputs}
        receipt=out/(label+'.json')
        argv=[sys.executable,'-B',str(script)]
        argv+=['--cli',str(exe),'--out',str(receipt)] if named_args else [str(exe),str(receipt)]
        if label == CLI_ENTRYPOINTS.LABEL: argv.append('--owned')
        env={'PATH':os.environ.get('PATH','/usr/bin:/bin'),'LANG':'C.UTF-8','LC_ALL':'C.UTF-8','TZ':'UTC',
             'HOME':str(home),'XDG_CONFIG_HOME':str(home/'config'),'XDG_CACHE_HOME':str(home/'cache'),
             'TMPDIR':str(scratch),'PYTHONDONTWRITEBYTECODE':'1','DO_NOT_TRACK':'1','SPANNERCG_NO_UPDATE_CHECK':'1',
             'GIT_CONFIG_NOSYSTEM':'1','GIT_CONFIG_GLOBAL':os.devnull,
             'LLVM_PROFILE_FILE':str(profiles/(label+'-%m-%p.profraw'))}
        row={'name':label,'script':relative,'script_sha256':input_sha[relative],
             'tracked_input_sha256':input_sha,'binary_sha256':sha,
             'argv':argv,'timeout_seconds':timeout,'passed':False}
        try:
            if list(profiles.glob(label+'-*.profraw')):
                raise RuntimeError('preexisting operational profile evidence')
            row.update(bounded_control(argv,root,env,out/(label+'.stdout'),out/(label+'.stderr'),timeout))
            members=sorted(profiles.glob(label+'-*.profraw'))
            good_profiles=[p for p in members if not p.is_symlink() and p.is_file()
                           and p.stat().st_nlink==1 and p.stat().st_size>0]
            row['profiles']=[{'name':p.name,'bytes':p.stat().st_size,'sha256':digest(p)} for p in good_profiles]
            if receipt.is_file() and not receipt.is_symlink() and receipt.stat().st_nlink==1:
                doc,receipt_sha=read_operational_receipt(receipt)
                row.update(receipt_sha256=receipt_sha,**operational_receipt(label,doc,sha,input_sha))
                if label in PORTAL.PROCESS_COUNTS:
                    PORTAL.check_profile_roster(label,row['direct_processes'],[p.name for p in good_profiles])
                    row['exact_profile_process_roster']=True
                    PORTAL.check_summary(label,row)
                if label == CLI_ENTRYPOINTS.LABEL:
                    CLI_ENTRYPOINTS.check_profile_roster(row['direct_processes'],[p.name for p in good_profiles])
                    row['exact_profile_process_roster']=True
                    CLI_ENTRYPOINTS.check_summary(row,CLI_ENTRYPOINTS.package_version(root))
            row['passed']=(row.get('actual_rc')==0 and row.get('timed_out') is False
                           and row.get('ownership_verified') is True and row.get('owned_drain') is True
                           and row.get('adopted')==[]
                           and bool(members) and len(good_profiles)==len(members)
                           and row.get('assertions')==expected and row.get('receipt_binary_matches') is True
                           and row.get('receipt_sources_match') is True
                           and (label not in (*PORTAL.PROCESS_COUNTS,CLI_ENTRYPOINTS.LABEL) or row.get('exact_profile_process_roster') is True)
                           and digest(exe)==sha and all(tracked_digest(root,path)==value for path,value in input_sha.items()))
            try:
                require_childless()
            except RuntimeError:
                row['owned_drain']=False
                raise
        except (OSError,ValueError,RuntimeError,subprocess.SubprocessError) as exc:
            row['passed']=False
            row['error']=type(exc).__name__
        rows.append(row)
        # A partial receipt is not a qualification; later controls may still
        # run and actual emitted LLVM counters are retained for diagnosis.
        if row.get('owned_drain') is not True:
            break
    return {'binary_sha256':sha,'controls':rows,'all_passed':len(rows)==len(OPERATIONAL_SPECS) and all(r['passed'] for r in rows),
            'scope':'Direct shared LLVM profiles only. Nested Git hooks clear ambient profile variables; their absent profiles are not credited.',
            'ownership':'Linux child subreaper and exact direct-child pidfds; no post-reap or PGID signals'}

def split_first_party(files):
    # Explicit separate modules included exclusively through #[cfg(test)].
    # Preserve the input roster; these counters still remain in all-Rust and
    # per-file evidence and are separately reported.
    test_only={'crates/cli/src/http_tests.rs','crates/cli/src/lifecycle/watch_events_test.rs','crates/indexer/src/overlay/tests.rs',
               'crates/indexer/src/goframe/bounds.rs','crates/indexer/src/resolution/bounds.rs',
               'crates/core/src/query/adaptive_controls.rs','crates/cli/src/navigation_markdown/flow_controls.rs'}
    return ({k:v for k,v in files.items() if k not in test_only},
            {k:files[k] for k in sorted(test_only) if k in files})

def summarize(root,build,profiles,upstream,extra=None,target_scope=None,external_controls=None,branch_map=None,summary_sink=None,lcov_map=None):
    llvm=llvm_dir()
    with tempfile.TemporaryDirectory() as tmp:
        tmp=Path(tmp);pr=sorted(profiles.glob('*.profraw'))
        if not pr:raise RuntimeError('no profile files')
        manifest=tmp/'inputs';manifest.write_text(''.join(f'{x}\n' for x in pr));merged=tmp/'coverage.profdata'
        subprocess.run([llvm/'llvm-profdata','merge','-sparse','-f',manifest,'-o',merged],check=True)
        exes=workspace_artifacts(root,build)
        args=[llvm/'llvm-cov','export','--summary-only',f'--instr-profile={merged}',exes[0]]
        for obj in exes[1:]:args+=['--object',obj]
        roster_before=None
        lcov_profile_before=None
        if branch_map is not None or lcov_map is not None:
            try:
                from branch_coordinates import roster_state
                roster_before=roster_state(merged,exes)
            except (OSError,ValueError,TypeError,ImportError):
                pass
        if lcov_map is not None:
            try:
                from lcov_gaps import profile_digest
                lcov_profile_before=profile_digest(merged)
            except (OSError,ValueError,TypeError,ImportError):
                pass
        exported=json.loads(cmd(*args,stderr=None))['data'][0]['files']
        if extra:
            args[2]='--skip-expansions'
            with extra.open('w') as stream:subprocess.run(args,stdout=stream,check=True)
        report,strict=coverage_summary(root,upstream,exported,exes,pr,llvm,target_scope,external_controls)
        if summary_sink is not None:summary_sink(report)
        if branch_map is not None:
            try:
                from branch_coordinates import capture
                coord_args=[*args[:2],'--skip-expansions','--skip-functions',*args[3:]]
                capture(root,report,strict,coord_args,branch_map,tmp,merged,exes,roster_before)
            except (OSError,ValueError,TypeError,KeyError,RuntimeError,ImportError,subprocess.SubprocessError,MemoryError,RecursionError):
                print('Unable to preserve optional missing branch coordinate receipt',file=sys.stderr)
        if lcov_map is not None:
            try:
                from lcov_gaps import capture
                lcov_args=[*args[:2],'--format=lcov','--skip-functions','--skip-expansions',*args[3:]]
                capture(root,report,strict,lcov_args,lcov_map,tmp,merged,exes,roster_before,lcov_profile_before)
            except (OSError,ValueError,TypeError,KeyError,RuntimeError,ImportError,subprocess.SubprocessError,MemoryError,RecursionError):
                print('Unable to preserve optional missing LCOV locations receipt',file=sys.stderr)
        return report

def coverage_summary(root,upstream,exported,exes,pr,llvm,target_scope,external_controls):
    files={}
    local={root / f for f in subprocess.check_output(['git','-C',root,'ls-files','-z','--','crates'],text=True).split('\0') if f.endswith('.rs')}
    for f in exported:
        full=Path(f['filename']).resolve()
        if full not in local:continue
        rel=str(full.relative_to(root));s=f['summary'];files[rel]={k:{'hit':s[k]['covered'],'total':s[k]['count']} for k in KEYS}
    def group(rel):
        pts=Path(rel).parts
        if pts[2] in ('examples','tests'):return 'tests_and_examples'
        if pts[2] not in ('src','build.rs'):return 'other_rust'
        if pts[1]=='kernel' and (upstream/'codegraph-kernel'/Path(*pts[2:])).is_file():return 'upstream_derived_kernel'
        return 'first_party_rust'
    groups=collections.defaultdict(dict)
    for name in sorted(files):groups[group(name)][name]=files[name]
    def agg(v):
        return {k:{'hit':sum(x[k]['hit'] for x in v.values()),'total':sum(x[k]['total'] for x in v.values())} for k in KEYS}
    strict,test_only=split_first_party(groups['first_party_rust'])
    report={'strict_first_party_without_separate_test_modules':agg(strict),'test_only_modules_under_src':test_only,'commit':cmd('git','-C',root,'rev-parse','HEAD'),'rustc':cmd('rustc','--version'),'llvm':cmd(llvm/'llvm-cov','--version').splitlines()[1].strip(),'method':'Rust workspace code (including Rust build scripts), LLVM source instrumentation, -Z coverage-options=branch/RUSTC_BOOTSTRAP=1, -C link-dead-code, debug with locked dependencies. Build plus cargo test --workspace; no denominator substitution for missing instrumentation. Includes embedded #[cfg(test)] blocks unless split out of production files. Branch counts are LLVM instrumentable branches, not MC/DC proof.','exclusions':'Registry dependencies, generated parser C/scanners and non-Rust support utilities are not part of this Rust coverage number. Tests/examples reported separately. Original-derived kernel shown separately, not silently discarded.','target_scope':target_scope,'external_controls':external_controls,'workspace_executables':len(exes),'profile_process_files':len(pr),'not_in_export':[str(p.relative_to(root)) for p in sorted(local) if str(p.relative_to(root)) not in files],'groups':{g:agg(fs) for g,fs in sorted(groups.items())},'per_file':files}
    return report,strict

def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('action',choices=['run','summarize']);parser.add_argument('--root',type=Path,required=True);parser.add_argument('--upstream',type=Path,required=True);parser.add_argument('--work',type=Path,required=True);parser.add_argument('--build-jsonl',type=Path);parser.add_argument('--profiles',type=Path);parser.add_argument('--output',type=Path);parser.add_argument('--full-export',type=Path);parser.add_argument('--missing-branch-map',type=Path);parser.add_argument('--missing-lcov-map',type=Path)
    a=parser.parse_args();root=a.root.resolve();work=a.work.resolve()
    if a.action=='run' and (a.build_jsonl or a.profiles):
        parser.error('run owns its build log and profiles; use summarize for external evidence')
    if a.missing_branch_map is not None and (a.output is None or a.missing_branch_map.resolve()==a.output.resolve() or (a.full_export is not None and a.missing_branch_map.resolve()==a.full_export.resolve())):
        parser.error('missing branch map requires a distinct summary output and separate full export path')
    if a.missing_lcov_map is not None and (a.output is None or any(a.missing_lcov_map.resolve()==p.resolve() for p in (a.output,a.full_export,a.missing_branch_map) if p is not None)):
        parser.error('missing LCOV map requires distinct summary, full export and v1 coordinate paths')
    target_scope,controls=run(root,work) if a.action=='run' else (None,None)
    def save_summary(values):
        rendered=json.dumps(values,indent=2)+'\n'
        if a.output:a.output.write_text(rendered);print(json.dumps(values['groups'],indent=2))
        else:print(rendered)
    summarize(root,(a.build_jsonl or work/'build.jsonl').resolve(),(a.profiles or work/'profiles').resolve(),a.upstream.resolve(),a.full_export,target_scope,controls,a.missing_branch_map,save_summary,a.missing_lcov_map)
    return int(controls is not None and not controls['all_passed'])
if __name__=='__main__':raise SystemExit(main())
