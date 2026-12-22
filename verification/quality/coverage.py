#!/usr/bin/env python3
"""Measure workspace-local Rust line/branch/function/region coverage using rustc and its matching LLVM.
Two commands: 'run' builds/runs tests at the requested checkout; 'summarize' reads an existing run.
Never modify production files. Use an empty disposable work directory. All omitted files are reported."""
import argparse,collections,json,os,shutil,subprocess,tempfile
from pathlib import Path
KEYS=['lines','branches','regions','functions']
WRAPPER='''#!/bin/sh
compiler=$1; shift
exec "$compiler" "$@" -C instrument-coverage -C link-dead-code -Z coverage-options=branch
'''
def cmd(*args,**kw):return subprocess.check_output(args,text=True,**kw).strip()
def llvm_dir():
    info=cmd('rustc','-vV');host=next(x.split(': ',1)[1] for x in info.splitlines() if x.startswith('host: '))
    return Path(cmd('rustc','--print','sysroot'))/'lib/rustlib'/host/'bin'
def run(root,work):
    work.mkdir(parents=True,exist_ok=False);(work/'profiles').mkdir()
    wrapper=work/'instrument-rust';wrapper.write_text(WRAPPER);wrapper.chmod(0o700)
    env=dict(os.environ,CARGO_TARGET_DIR=str(work/'target'),CARGO_INCREMENTAL='0',CARGO_BUILD_JOBS='1',RUSTC_WORKSPACE_WRAPPER=str(wrapper),LLVM_PROFILE_FILE=str(work/'profiles/%m-%p.profraw'),RUSTC_BOOTSTRAP='1',CARGO_PROFILE_DEV_DEBUG='1',CARGO_PROFILE_TEST_DEBUG='1')
    with open(work/'build.jsonl','w') as log:
        subprocess.run(['cargo','test','--workspace','--locked','--message-format=json'],cwd=root,stdout=log,check=True,env=env)
def summarize(root,build,profiles,upstream,extra=None):
    llvm=llvm_dir()
    with tempfile.TemporaryDirectory() as tmp:
        tmp=Path(tmp);pr=sorted(profiles.glob('*.profraw'))
        if not pr:raise RuntimeError('no profile files')
        manifest=tmp/'inputs';manifest.write_text(''.join(f'{x}\n' for x in pr));merged=tmp/'coverage.profdata'
        subprocess.run([llvm/'llvm-profdata','merge','-sparse','-f',manifest,'-o',merged],check=True)
        exes=set()
        for line in build.read_text().splitlines():
            if not line.startswith('{'):continue
            v=json.loads(line)
            if v.get('reason')!='compiler-artifact':continue
            e=v.get('executable')
            if e and Path(e).is_file() and str(root) in v.get('manifest_path',''):exes.add(e)
            # build-script targets are separate instrumented executable objects; Cargo omits 'executable'.
            if str(root) in v.get('manifest_path','') and 'custom-build' in v.get('target',{}).get('kind',[]):
                exes.update(x for x in v.get('filenames',[]) if os.access(x,os.X_OK))
        exes=sorted(exes)
        if not exes:raise RuntimeError('no workspace instrumented executables found')
        args=[llvm/'llvm-cov','export','--summary-only',f'--instr-profile={merged}',exes[0]]
        for obj in exes[1:]:args+=['--object',obj]
        exported=json.loads(cmd(*args,stderr=None))['data'][0]['files']
        if extra:
            args[2]='--skip-expansions'
            with extra.open('w') as stream:subprocess.run(args,stdout=stream,check=True)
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
    # These modules are included exclusively via #[cfg(test)], even though their
    # paths are under src/. Keep the historical grouping above and give a stricter
    # tally; don't drop either set of counters from the exported per-file evidence.
    test_only={'crates/cli/src/http_tests.rs','crates/cli/src/lifecycle/watch_events_test.rs','crates/indexer/src/overlay/tests.rs',
               'crates/indexer/src/goframe/bounds.rs','crates/indexer/src/resolution/bounds.rs'}
    strict={k:v for k,v in groups['first_party_rust'].items() if k not in test_only}
    return {'strict_first_party_without_separate_test_modules':agg(strict),'test_only_modules_under_src':{k:files[k] for k in sorted(test_only) if k in files},'commit':cmd('git','-C',root,'rev-parse','HEAD'),'rustc':cmd('rustc','--version'),'llvm':cmd(llvm/'llvm-cov','--version').splitlines()[1].strip(),'method':'Rust workspace code (including Rust build scripts), LLVM source instrumentation, -Z coverage-options=branch/RUSTC_BOOTSTRAP=1, -C link-dead-code, debug with locked dependencies. Build plus cargo test --workspace; no denominator substitution for missing instrumentation. Includes embedded #[cfg(test)] blocks unless split out of production files. Branch counts are LLVM instrumentable branches, not MC/DC proof.','exclusions':'Registry dependencies, generated parser C/scanners and non-Rust support utilities are not part of this Rust coverage number. Tests/examples reported separately. Original-derived kernel shown separately, not silently discarded.','workspace_executables':len(exes),'profile_process_files':len(pr),'not_in_export':[str(p.relative_to(root)) for p in sorted(local) if str(p.relative_to(root)) not in files],'groups':{g:agg(fs) for g,fs in sorted(groups.items())},'per_file':files}
def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('action',choices=['run','summarize']);parser.add_argument('--root',type=Path,required=True);parser.add_argument('--upstream',type=Path,required=True);parser.add_argument('--work',type=Path,required=True);parser.add_argument('--build-jsonl',type=Path);parser.add_argument('--profiles',type=Path);parser.add_argument('--output',type=Path);parser.add_argument('--full-export',type=Path)
    a=parser.parse_args();root=a.root.resolve();work=a.work.resolve()
    if a.action=='run':run(root,work)
    values=summarize(root,(a.build_jsonl or work/'build.jsonl').resolve(),(a.profiles or work/'profiles').resolve(),a.upstream.resolve(),a.full_export)
    rendered=json.dumps(values,indent=2)+'\n'
    if a.output:a.output.write_text(rendered);print(json.dumps(values['groups'],indent=2))
    else:print(rendered)
if __name__=='__main__':main()
