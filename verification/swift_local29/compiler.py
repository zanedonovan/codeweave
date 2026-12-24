#!/usr/bin/env python3
"""Actual Swift frontend compiler semantic controls; never executes fixture code."""
import argparse,json,os,re,subprocess,tempfile
from pathlib import Path
from fixtures import *
def measure(up,tool,sdk_receipt):
    sdk=json.loads(sdk_receipt.read_text()); assert sha(tool)==sdk['compiler_sha256']
    result=dict(upstream=PIN,source_sha256=SOURCE_SHA,fixture_sha256=ORIGINAL_SHA,selector_sha256=sha(HERE/'fixture.cjs'),generator_sha256=sha(HERE/'fixtures.py'),driver_sha256=sha(Path(__file__)),sdk_receipt_sha256=sha(sdk_receipt),compiler_sha256=sha(tool),version=sdk['version'],cases={})
    with tempfile.TemporaryDirectory() as d:
        w=Path(d); env=dict(os.environ,HOME=str(w),XDG_CACHE_HOME=str(w/'cache'),NO_COLOR='1')
        for i,(label,cfg) in enumerate(cases(up).items()):
            sub=w/f'case{i}';sub.mkdir();files=cfg['files']
            for k,src in files.items():(sub/k).write_bytes(src.encode())
            command=[tool,'-emit-silgen','-parse-as-library','-module-name','ReceiverProof','-module-cache-path',w/'module-cache','-primary-file',sub/'svc.swift',*[sub/k for k in files if k!='svc.swift']]
            p=subprocess.run(command,cwd=sub,env=env,capture_output=True,timeout=60)
            observed=dict(inputs_sha256={k:sha_bytes(s.encode())for k,s in files.items()},accepted=p.returncode==0)
            if cfg['error'] is not None:
                stderr=p.stderr.decode(errors='replace'); assert p.returncode!=0 and cfg['error'] in stderr,(label,stderr)
                observed['diagnostic_class']=cfg['error']; observed['diagnostic_sha256']=sha_bytes(stderr.replace(str(sub),'$FIXTURE').replace(str(w),'$CACHE').encode())
            else:
                assert p.returncode==0,(label,p.stderr.decode(errors='replace'))
                sil=p.stdout.decode(); block=sil.split('// use()',1)[1].split('} // end sil function',1)[0]
                # Handle both virtual and statically referenced method SIL, e.g. fileprivate/final methods.
                targets=set(re.findall(r'#([A-Za-z_][A-Za-z_0-9]*)\.log(?:\s|:)',block))|set(re.findall(r'// function_ref ([A-Za-z_][A-Za-z_0-9]*)\.log\(',block))
                ctors=set(re.findall(r'// function_ref ([A-Za-z_][A-Za-z_0-9]*)\.__allocating_init\(',block))
                assert targets=={cfg['compiler']} and cfg['compiler'] in ctors,(label,targets,ctors,block)
                observed['member_owner']=next(iter(targets));observed['constructor_owners']=sorted(ctors)
                observed['sil_sha256']=sha_bytes(p.stdout)
            result['cases'][label]=observed
    return result
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__)
    for k in ('upstream','compiler','sdk_receipt','output'):a.add_argument(k,type=Path)
    p=a.parse_args(); d=measure(p.upstream.resolve(),p.compiler.resolve(),p.sdk_receipt.resolve());p.output.write_text(json.dumps(d,indent=2)+'\n');print(f"{len(d['cases'])} actual compiler cases; {sum(c['accepted']for c in d['cases'].values())} accepted")
