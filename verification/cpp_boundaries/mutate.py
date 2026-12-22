#!/usr/bin/env python3
"""Compile selected mutations as independent rustc executables, never in the release build."""
import argparse,hashlib,json,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[1]
KERNEL=ROOT/'crates/kernel/src'
FILES={'member_operator.rs':KERNEL/'ccpp/member_operator.rs','terminal_member.rs':KERNEL/'kotlin/terminal_member.rs','limits.rs':KERNEL/'limits.rs','textutil.rs':KERNEL/'textutil.rs','main.rs':HERE/'guard_probe.rs'}
MUTANTS=[
 ('disable explicit equality', 'member_operator.rs',' | "=="', '', 'EQ spelling'),
 ('increase gap cap', 'member_operator.rs','gap.len() > 16','gap.len() > 17','gap cap'),
 ('admit nonempty receiver argument', 'member_operator.rs','args.child_count() == 2','args.child_count() >= 2','nonempty inner call'),
 ('ignore immutable binding kind','terminal_member.rs','== Some("val")','!= Some("nothing")','mutable property refusal'),
 ('disable wrapped property','terminal_member.rs','(n.is_error()','(false && n.is_error()','valid val wrapper'),
]
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def one(out, dirs, kernel, regex, mut):
 with tempfile.TemporaryDirectory(dir=out) as d:
    dst=Path(d)
    for k,f in FILES.items():shutil.copyfile(f,dst/k)
    if mut:
        title,name,old,new,expected=mut
        p=dst/name;s=p.read_text()
        if s.count(old)!=1:raise RuntimeError('mutation source drift: '+title)
        p.write_text(s.replace(old,new))
    cmd=['rustc','--edition=2021','-Awarnings',str(dst/'main.rs'),'--extern','cg_kernel='+str(kernel),'--extern','regex='+str(regex),'-o',str(dst/'probe')]
    for dr in dirs:cmd+=['-Ldependency='+str(dr),'-Lnative='+str(dr)]
    subprocess.run(cmd,check=True,timeout=60)
    p=subprocess.run([dst/'probe'],capture_output=True,text=True,timeout=15)
    if not mut and p.returncode!=0:raise RuntimeError('baseline assertion failed: '+p.stderr)
    if mut and (p.returncode==0 or expected not in p.stderr):raise RuntimeError('mutant survived or wrong failure: '+title+' '+p.stderr)
    return dict(name=mut[0] if mut else 'unchanged production source',binary_sha256=digest(dst/'probe'),result='killed_expected_assertion' if mut else 'passed',assertion=expected if mut else None)
def main():
 a=argparse.ArgumentParser(description=__doc__);a.add_argument('target',type=Path);a.add_argument('output',type=Path);args=a.parse_args()
 t=args.target.resolve(); candidates=lambda n:sorted(t.rglob('lib'+n+'-*.rlib'),key=lambda p:(-p.stat().st_mtime,p.as_posix()))
 kernel=candidates('cg_kernel')[0];regex=candidates('regex')[0];files={p.parent for p in t.rglob('*.rlib')};dirs=sorted(files|{p.parent for p in t.rglob('*.a')})
 with tempfile.TemporaryDirectory() as work:result=[one(work,dirs,kernel,regex,m) for m in [None,*MUTANTS]]
 args.output.write_text(json.dumps(dict(scope='Source-module probes with real prebuilt grammars and production helpers. No CLI, full mutation score, or new linked LLVM coverage claim.',toolchain=subprocess.check_output(['rustc','-V'],text=True).strip(),sources_sha256={k:digest(f) for k,f in FILES.items()},mutation_runner_sha256=digest(Path(__file__)),kernel_grammar_rlib_sha256=digest(kernel),results=result),indent=2)+'\n')
if __name__=='__main__':main()
