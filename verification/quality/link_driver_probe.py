#!/usr/bin/env python3
"""Pass through the real cc driver unchanged; witness actual Rust link invocations on this QA build."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

def rust_link(args):
    # The Rust GNU driver passes its symbol/object groups to cc for linking.
    # Do not mistake discovery probes or C/grammar object compilations for a link.
    if '-o' not in args or any(x in args for x in ('-c','-S','-E','-M','-MM','-shared-libgcc')):
        return None
    if not any(x.endswith(('.rlib','.rcgu.o')) for x in args):
        return None
    return Path(args[args.index('-o')+1])

def sample(d):
    result={}
    for path in [d,Path(os.environ['CW_QA_SCRATCH'])]:
        dev=path.stat().st_dev
        s=os.statvfs(path)
        result['%d:%d'%(os.major(dev),os.minor(dev))]=[s.f_bavail*s.f_frsize,s.f_favail]
    return result

def main(args):
    real=os.environ['CW_QA_REAL_CC']; result=rust_link(args)
    if result is None:os.execv(real,[real,*args])
    d=Path(os.environ['CW_QA_REPORT']); output=result.resolve()
    # Ignore expected unrelated SDKs or tests which invoke their own compiler.
    if not (output.is_relative_to(d/'cov') or output.is_relative_to(d/'probe-target')):
        os.execv(real,[real,*args])
    stage='workspace' if output.is_relative_to(d/'cov') else 'auxiliary_transports'
    t0=time.time_ns();start=sample(d)
    ret=subprocess.run([real,*args],check=False).returncode
    end=sample(d);t1=time.time_ns()
    rec=dict(stage=stage,output=output.relative_to(d).as_posix(),start_ns=t0,end_ns=t1,start=start,end=end,exit=ret,
             arg_count=len(args),arg_digest=hashlib.sha256(b'\0'.join(os.fsencode(x) for x in args)).hexdigest())
    record=(json.dumps(rec,separators=(',',':'))+'\n').encode()
    fd=os.open(d/'link-invocations.jsonl',os.O_APPEND|os.O_WRONLY|os.O_CREAT,0o600)
    try:assert os.write(fd,record)==len(record)
    finally:os.close(fd)
    return 128-ret if ret<0 else ret
if __name__=='__main__':sys.exit(main(sys.argv[1:]))
