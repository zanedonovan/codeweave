#!/usr/bin/env python3
"""Replay two complete pinned describe groups: original test bodies, no fixture eval."""
import argparse, hashlib, importlib.util, json, re, shutil, subprocess, tempfile
from pathlib import Path
H=Path(__file__).resolve().parents[1]/'resolution_bodies'
s=importlib.util.spec_from_file_location('resolver',H/'run.py'); r=importlib.util.module_from_spec(s);s.loader.exec_module(r)
p=argparse.ArgumentParser();p.add_argument('upstream',type=Path);p.add_argument('binary',type=Path);p.add_argument('output',type=Path);p.add_argument('--objc',action='store_true');a=p.parse_args()
up=a.upstream.resolve(); pinned=r.portable.pinned_tests(up,r.portable.PIN,r.FILES)
sites=json.loads(subprocess.check_output(['node',H/'sites.cjs',up]))
assert sites==json.loads((H/'body_manifest.json').read_text())
prefix=('Objective-C chained message-send',) if a.objc else ('C++ explicit operator-call','Kotlin chained companion-factory')
cases=[c for c in sites['cases'] if c['group'].startswith(prefix)]
assert [c['line'] for c in cases]==([4397,4426,4459,4486] if a.objc else [3526,3554,3682,3704,3723])
groups=list(dict.fromkeys(c['group'] for c in cases))
pattern='^Resolution Module (?:'+'|'.join(map(re.escape,groups))+') '
with tempfile.TemporaryDirectory() as work:
    base=Path(work);exe=base/'codeweave';shutil.copy2(a.binary.resolve(),exe)
    kw=dict(require_assertions=True,pattern=pattern,expected_count=len(cases),adapter_path=H/'adapter.mjs',alias_names=r.ALIASES)
    ref=r.portable.lane(base,up,exe,False,pinned,**kw);native=r.portable.lane(base,up,exe,True,pinned,**kw)
    result=r.bind(cases,ref,native)
    assert r.portable.pinned_tests(up,r.portable.PIN,r.FILES)==pinned
    d=dict(upstream=r.portable.PIN,binary_sha256=r.portable.digest(exe),source_sha256=hashlib.sha256(pinned['resolution']).hexdigest(),cases=result,
           scope='Unchanged original tests from complete selected describe groups via the Rust CLI and the pinned original. No claim for runtime execution or full graph parity.')
a.output.write_text(json.dumps(d,indent=2)+'\n')
print([(x['line'],x['rust']['phase'],x['rust']['status']) for x in result])
if any(x['reference']['status']!='passed' or x['rust']['status']!='passed' for x in result):raise SystemExit(1)
