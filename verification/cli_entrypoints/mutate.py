"""Compile the real standalone argument-normalizer module and three one-site behavioral variants."""
import argparse, hashlib, json, os, subprocess,tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
FAULTS=[
('consume a trailing subcommand option','if let [_, flag] = argv.as_mut_slice() {','if let Some(flag) = argv.last_mut() {','embedded_options_are_not_global_aliases'),
('drop the single-dash word alias','flag == "-v" || flag == "-version"','flag == "-v"','both_legacy_version_spellings_are_standalone_aliases'),
('accept a non-version prefix','flag == "-v" || flag == "-version"','flag.to_string_lossy().starts_with("-v")','native_options_and_operands_are_untouched')]
def run(rev,out):
    commit=subprocess.check_output(['git','-C',ROOT,'rev-parse',rev+'^{commit}'],text=True).strip()
    src=subprocess.check_output(['git','-C',ROOT,'show',commit+':crates/cli/src/entry_args.rs']).decode()
    rows=[]
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w)
        def trial(body,test=None):
            (tmp/'entry_args.rs').write_text(body)
            (tmp/'main.rs').write_text('mod entry_args;\n')
            subprocess.run(['rustc','--edition=2021','--test','main.rs','-o','args'],cwd=tmp,capture_output=True,check=True)
            return subprocess.run([tmp/'args',*(['--exact','entry_args::tests::'+test] if test else [])],cwd=tmp,capture_output=True,text=True,timeout=10)
        good=trial(src)
        if good.returncode!=0 or '3 passed; 0 failed' not in good.stdout:raise RuntimeError('unmodified module failed')
        for label,old,new,name in FAULTS:
            if src.count(old)!=1:raise RuntimeError('mutant site is not unique')
            r=trial(src.replace(old,new),name);state='survived' if r.returncode==0 and '1 passed' in r.stdout else None
            if r.returncode and ('entry_args::tests::'+name+' ... FAILED') in r.stdout and '0 passed; 1 failed' in r.stdout:state='killed'
            if not state:raise RuntimeError('mutation did not exercise the named test')
            rows.append({'fault':label,'outcome':state,'failing_test':name})
    out.write_text(json.dumps({'revision':commit,'module_sha256':hashlib.sha256(src.encode()).hexdigest(),'runner_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),'control':'3 passed','results':rows},indent=2)+'\n')
    print([a['outcome'] for a in rows]);return all(r['outcome']=='killed' for r in rows)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('revision');p.add_argument('out',type=Path);a=p.parse_args();raise SystemExit(0 if run(a.revision,a.out) else 1)
