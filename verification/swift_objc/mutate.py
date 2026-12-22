#!/usr/bin/env python3
"""Replay 3 precisely scoped source faults via isolated rustc invocations.

Cargo captures unmodified build commands once. Mutated source and linker destinations
exist only in a TemporaryDirectory, never in the normal cargo target.
"""
import argparse,hashlib,json,os,shutil,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
R=H.parents[1]
SUITE='member_syntax'
MUTANTS=[
 ('claim getter-only var has implicit setter','swift_objc/declaration.rs','children(v).any(|x| x.kind() == "computed_setter")','v.kind() == "computed_property"','swift_selector_candidates_are_source_attached_owner_qualified_and_readonly_aware'),
 ('ignore typed Objective-C parameter identity','swift_objc/receiver.rs','&& &s[n.byte_range()] == class','','objective_c_actual_site_needs_explicit_scoped_owner_and_matching_selector'),
 ('allow @objc arity mismatch','swift_objc.rs','selector(custom) == Some(labels.len())','selector(custom).is_some()','swift_selector_refuses_invalid_or_colliding_attributes_and_competing_source'),
]
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def capture(w,kind):
 wrapper=w/'capture-rustc';wrapper.write_text('''#!/usr/bin/env python3
import json,os,sys
args=sys.argv[1:]
if '--crate-name' in args and args[args.index('--crate-name')+1]==os.environ['CAPTURE_NAME']:
 open(os.environ['CAPTURE_FILE'],'w').write(json.dumps([os.getcwd(),args,{k:v for k,v in os.environ.items() if k.startswith("CARGO_") or k=="OUT_DIR"}]))
os.execvp(args[0],args)
''');wrapper.chmod(0o755)
 name='cg_extract' if kind=='lib' else SUITE
 out=w/(name+'.json');env={**os.environ,'RUSTC_WRAPPER':str(wrapper),'CAPTURE_NAME':name,'CAPTURE_FILE':str(out)}
 args=['cargo','rustc','--locked','--offline','-p','cg-extract',*(['--lib'] if kind=='lib' else ['--test',SUITE]),'--','--cfg','codeweave_source_probe_'+str(os.getpid())]
 proc=subprocess.run(args,cwd=R,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=300)
 if proc.returncode or not out.exists():raise RuntimeError('failed unmodified compiler capture: '+proc.stdout.decode()[-1500:])
 cwd,args,env2=json.loads(out.read_text());return Path(cwd),args,{**os.environ,**env2}
def spawn_frozen(captured,out,source=None,library=None):
 cwd,cmd,env=captured;cmd=cmd.copy();cmd[cmd.index('--out-dir')+1]=str(out)
 if source:
    at=next(i for i,x in enumerate(cmd) if x.endswith('crates/extract/src/lib.rs') or x=='src/lib.rs');cmd[at]=str(source)
 if library:
    at=next(i for i,x in enumerate(cmd) if x.startswith('cg_extract=') and x.endswith('.rlib'));cmd[at]='cg_extract='+str(library)
 cp=subprocess.run(cmd,cwd=cwd,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=130)
 if cp.returncode:raise RuntimeError('failed isolated compilation: '+cp.stderr.decode()[-2500:])
def main():
 a=argparse.ArgumentParser(description=__doc__);a.add_argument('output',type=Path);args=a.parse_args();rows=[]
 with tempfile.TemporaryDirectory() as work:
    w=Path(work);lib,test=capture(w,'lib'),capture(w,'test')
    src=w/'src';shutil.copytree(R/'crates/extract/src',src);
    for i,mut in enumerate([None,*MUTANTS]):
        out=w/'out';out.mkdir();f=src/(mut[1] if mut else 'swift_objc.rs');original=f.read_text();s=original
        if mut:
            name,_,from_,to,selection=mut
            if s.count(from_)!=1:raise RuntimeError('source drift: '+name)
            s=s.replace(from_,to)
        else:name='unchanged compiled SDK';selection=''
        f.write_text(s);spawn_frozen(lib,out,source=src/'lib.rs')
        rlib,=out.glob('libcg_extract-*.rlib');spawn_frozen(test,out,library=rlib)
        exe,=[p for p in out.glob(SUITE+'-*') if p.is_file() and os.access(p,os.X_OK)];res=subprocess.run([exe,selection,'--test-threads=1'],cwd=R,capture_output=True,timeout=30)
        stdout=(res.stdout+res.stderr).decode()
        if mut and (res.returncode==0 or selection+' ... FAILED' not in stdout):raise RuntimeError('survived or incorrect failure: '+name+' '+stdout[-500:])
        if not mut and (res.returncode!=0 or '10 passed;' not in stdout):raise RuntimeError('baseline verification failed: '+stdout[-1200:])
        rows.append(dict(name=name,assertion=selection,result='killed_expected_assertion' if mut else 'passed',mutated_source_sha256=digest(f),binary_sha256=digest(exe)))
        f.write_text(original);shutil.rmtree(out)
 args.output.write_text(json.dumps(dict(scope='3 selected separately compiled SDK mutations, not full-workspace score. Unchanged Cargo build captures only; all mutations compiled with rustc into a fresh private destination. No shared managed target contains a changed-source artifact.',runner_sha256=digest(Path(__file__)),results=rows),indent=2)+'\n')
if __name__=='__main__':main()
