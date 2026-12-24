"""Compile selected, predeclared faults in the exact admission module and run real descriptor tests."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

ROOT=Path(__file__).resolve().parents[2]
PREFIX='unix::tests::'
FAULTS=[
    ('disable-deadline','return Ok(Admission::TimedOut);','return Ok(Admission::Bypass);','open_empty_pipe_times_out_and_zero_bypasses_non_pipe'),
    ('consume-first-byte','return Ok(Admission::Ready);','''if p.revents & libc::POLLIN != 0 {
                    let mut byte=0u8;
                    let _=unsafe{libc::read(fd.as_raw_fd(), (&mut byte as *mut u8).cast(), 1)};
                }
                return Ok(Admission::Ready);''','untouched_pipe_byte_and_eof'),
    ('remove-timeout-cap','ensure!(ms <= MAX_MS, "stdio startup timeout exceeds 86400000 ms");','let _ = MAX_MS;','strict_timeout_grammar_and_disable'),
    ('omit-launcher-stream','FileType::Socket => local_stream_socket(fd),','FileType::Socket => false,','connected_unix_stream_matches_pipe_without_consuming_data'),
    ('admit-unclassified-sockets','FileType::Socket => local_stream_socket(fd),','FileType::Socket => true,','datagram_and_tcp_bypass_without_timeout_parse'),
]

def sha(data):return hashlib.sha256(data).hexdigest()


def run(revision,build):
    commit=subprocess.check_output(['git','-C',ROOT,'rev-parse',revision+'^{commit}'],text=True).strip()
    src=subprocess.check_output(['git','-C',ROOT,'show',commit+':crates/cli/src/stdio_startup.rs']).decode()
    def fingerprints(name):return list(build.glob('build/*/*/fingerprint/'+name))+list(build.glob('.fingerprint/*/'+name))
    fp,=[f for f in fingerprints('test-lib-codeweave_cli') if json.loads(Path(str(f)+'.json').read_text())['features']=='[]']
    deps=json.loads(Path(str(fp)+'.json').read_text())['deps']
    externs=[];bound={}
    for name in ('anyhow','rustix','libc','tempfile'):
        d,=[r for r in deps if r[1]==name]
        ident=d[-1].to_bytes(8,'little').hex()
        target,=[f for f in fingerprints('lib-'+name) if f.read_text()==ident]
        if target.parent.name=='fingerprint':
            parent=target.parent.parent
            obj=parent/'out'/('lib'+name+'-'+parent.name+'.rlib')
        else:obj=build/'deps'/('lib'+name+'-'+target.parent.name.rsplit('-',1)[1]+'.rlib')
        if not obj.is_file():raise ValueError('missing selected compiler dependency '+name)
        bound[name]=sha(obj.read_bytes());externs+=['--extern',name+'='+str(obj)]
    dirs={p.parent for pattern in ('*.rlib','*.so','*.dylib') for p in build.rglob(pattern)}
    args=externs+['-Ldependency='+str(d) for d in sorted(dirs)]
    rows=[]
    with tempfile.TemporaryDirectory() as work:
        t=Path(work);p=t/'admission.rs';exe=t/'tests'
        def compile_run(body,name=None):
            p.write_text(body)
            r=subprocess.run(['rustc','--edition=2021','--test','--crate-name','stdio_startup',*args,p,'-o',exe],cwd=t,capture_output=True,timeout=100)
            if r.returncode:raise RuntimeError('mutant did not compile; not a kill')
            return subprocess.run([exe,*(['--exact',name] if name else [])],cwd=t,capture_output=True,text=True,timeout=30)
        good=compile_run(src)
        assert good.returncode==0 and '5 passed; 0 failed' in good.stdout
        for label,old,new,name in FAULTS:
            assert src.count(old)==1,label
            test=PREFIX+name;res=compile_run(src.replace(old,new),test)
            if res.returncode==0 and '1 passed' in res.stdout:outcome='survived'
            elif res.returncode!=0 and '0 passed; 1 failed' in res.stdout and 'test '+test+' ... FAILED' in res.stdout and 'panicked at' in res.stdout:outcome='killed'
            else:raise RuntimeError('invalid test result '+label)
            rows.append({'fault':label,'failing_test':test,'outcome':outcome});print(label,outcome,flush=True)
    return {'source_commit':commit,'module_sha256':sha(src.encode()),'runner_sha256':sha(Path(__file__).read_bytes()),'dependency_sha256':bound,'baseline_passed':5,'results':rows,'scope':'Exact selected compiling module faults, genuine descriptors, no compiler error or timeout credited. Not a whole-program score.'}

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('revision');p.add_argument('build',type=Path);p.add_argument('out',type=Path);a=p.parse_args();d=run(a.revision,a.build.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n');raise SystemExit(0 if all(r['outcome']=='killed' for r in d['results']) else 1)
