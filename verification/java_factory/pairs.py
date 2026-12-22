#!/usr/bin/env python3
"""Replay both complete Java groups without rewriting any upstream assertion or fixture."""
import argparse, hashlib, importlib.util, json, re, shutil, tempfile
from pathlib import Path
RES=Path(__file__).resolve().parents[1]/'resolution_bodies'
spec=importlib.util.spec_from_file_location('resolution_replay',RES/'run.py')
resolution=importlib.util.module_from_spec(spec);spec.loader.exec_module(resolution)
GROUPS=('Java chained static-factory call resolution (#645/#608 mechanism)',
        'Chained call resolves a method on a supertype (conformance, #750)')
def measure(up,exe):
    p=resolution.portable;pinned=p.pinned_tests(up,p.PIN,resolution.FILES)
    sites=json.loads(resolution.subprocess.check_output(['node',RES/'sites.cjs',up]))
    if sites!=json.loads((RES/'body_manifest.json').read_text()):raise ValueError('pinned declaration set changed')
    cases=[x for x in sites['cases'] if x['group'] in GROUPS]
    if [x['line'] for x in cases]!=[3616,3635,3654,3881,3900,3917]:raise ValueError('unexpected body selection')
    with tempfile.TemporaryDirectory() as work:
        d=Path(work);f=d/'codeweave';shutil.copy2(exe,f)
        opts=dict(require_assertions=True,pattern='^Resolution Module (?:'+'|'.join(map(re.escape,GROUPS))+') ',
                  expected_count=6,adapter_path=RES/'adapter.mjs',alias_names=resolution.ALIASES)
        ref=p.lane(d,up,f,False,pinned,**opts);rust=p.lane(d,up,f,True,pinned,**opts)
        if p.pinned_tests(up,p.PIN,resolution.FILES)!=pinned:raise ValueError('upstream changed')
        bound=resolution.bind(cases,ref,rust)
        return {'upstream':p.PIN,'binary_sha256':p.digest(f),'resolution_test_sha256':hashlib.sha256(pinned['resolution']).hexdigest(),
                'adapter_sha256':p.digest(RES/'adapter.mjs'),'runner_sha256':p.digest(RES/'run.py'),
                'lane_sha256':p.digest(Path(p.__file__)),'scope':'Two complete groups, actual native CLI index and stored incoming calls; declared targets, not runtime dispatch.',
                'total':6,'reference_passed':sum(r['status']=='passed' for r in ref.values()),
                'native_passed':sum(r['status']=='passed' for r in rust.values()),'cases':bound}
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('upstream',type=Path);a.add_argument('binary',type=Path);a.add_argument('output',type=Path);v=a.parse_args()
    r=measure(v.upstream.resolve(),v.binary.resolve());v.output.write_text(json.dumps(r,indent=2)+'\n')
    print({k:r[k] for k in ('total','reference_passed','native_passed')})
    if r['reference_passed']!=r['total'] or r['native_passed']!=r['total']:raise SystemExit(1)
