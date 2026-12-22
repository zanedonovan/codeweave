#!/usr/bin/env python3
"""Measure just template source coverage by its two test targets; no estimated percentages."""
import argparse,json,os,re,shutil,subprocess,tempfile
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',required=True,type=Path);p.add_argument('--target',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--misses',type=Path,help='optional uncovered source lines report for contributors');a=p.parse_args()
root=a.root.resolve()
with tempfile.TemporaryDirectory(prefix='template-cov-') as tmp:
    w=Path(tmp);(w/'crates').mkdir()
    shutil.copytree(root/'crates/extract',w/'crates/extract')
    # Force Cargo to rebuild only this temporary crate: a shared target can otherwise
    # reuse a previously instrumented binary containing another removed temporary path.
    for src in [w/'crates/extract/src/lib.rs',*(w/'crates/extract/src/templates').glob('*.rs'),*(w/'crates/extract/tests').glob('template*.rs')]:
        with src.open('a') as f:f.write('\n// coverage invocation '+w.name+'\n')
    for d in (root/'crates').iterdir():
        if d.is_dir() and d.name!='extract':(w/'crates'/d.name).symlink_to(d, target_is_directory=True)
    (w/'verification').symlink_to(root/'verification',target_is_directory=True)
    for n in ('Cargo.toml','Cargo.lock'):shutil.copy2(root/n,w/n)
    wrap=w/'compiler';wrap.write_text("""#!/bin/sh
compiler=$1; shift
case " $* " in
  *" --crate-name cg_extract "*|*" --crate-name template_boundaries "*|*" --crate-name template_oracle "*) exec "$compiler" "$@" -C instrument-coverage -C link-dead-code -Z coverage-options=branch ;;
  *) exec "$compiler" "$@" ;;
esac
""")
    wrap.chmod(0o700)
    env={**os.environ,'RUSTC_WRAPPER':str(wrap),'CARGO_TARGET_DIR':str(a.target.resolve()),'RUSTC_BOOTSTRAP':'1','LLVM_PROFILE_FILE':str(w/'%m-%p.profraw')}
    cmd=['cargo','test','--offline','--locked','-p','cg-extract','--test','template_boundaries','--test','template_oracle','--no-run','--message-format=json']
    build=subprocess.run(cmd,cwd=w,env=env,check=True,stdout=subprocess.PIPE,text=True)
    binaries=[]
    for line in build.stdout.splitlines():
        o=json.loads(line)
        if o.get('executable') and 'test' in o['target']['kind']:binaries.append(o['executable'])
    for b in binaries:subprocess.run([b],env=env,cwd=w,check=True,stdout=subprocess.DEVNULL)
    sysroot=Path(subprocess.check_output(['rustc','--print','sysroot'],text=True).strip())
    host=next(line.split(': ',1)[1] for line in subprocess.check_output(['rustc','-vV'],text=True).splitlines() if line.startswith('host:'))
    llvm=sysroot/'lib/rustlib'/host/'bin'
    subprocess.run([llvm/'llvm-profdata','merge','-sparse','-o',w/'merged',*w.glob('*.profraw')],check=True)
    args=[str(llvm/'llvm-cov'),'export','--summary-only','--instr-profile='+str(w/'merged'),binaries[0]]
    for b in binaries[1:]:args+=['-object',b]
    data=json.loads(subprocess.check_output(args))
    rows={}
    prefix=str(w/'crates/extract/src/templates')+'/'
    for item in data['data'][0]['files']:
        if item['filename'].startswith(prefix):
            rows[item['filename'][len(prefix):]]={k:{field:item['summary'][k][field] for field in ('covered','count')} for k in ('lines','functions','branches','regions')}
    if not rows:raise RuntimeError('No template instrumented files in LLVM report')
    if a.misses:
        gaps={}
        for name in sorted(rows):
            show=[str(llvm/'llvm-cov'),'show','--instr-profile='+str(w/'merged'),binaries[0]]
            for b in binaries[1:]:show+=['-object',b]
            result=subprocess.check_output([*show,'--',prefix+name],text=True)
            gaps[name]=[int(m.group(1)) for m in re.finditer(r'^\s*(\d+)\|\s*0\|',result,re.M)]
        a.misses.write_text(json.dumps(gaps,indent=2)+'\n')
    totals={k:{field:sum(r[k][field] for r in rows.values()) for field in ('covered','count')} for k in ('lines','functions','branches','regions')}
    a.output.write_text(json.dumps({'scope':'only the five Rust template adapter source files, instrumented by two named integration suites; excludes native grammars, other project crates and dependencies','rustc':subprocess.check_output(['rustc','--version'],text=True).strip(),'test_targets':['template_boundaries','template_oracle'],'totals':totals,'files':rows},indent=2)+'\n')
