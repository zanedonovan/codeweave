#!/usr/bin/env python3
"""All pinned archive replacement declarations; the actual one-platform exclusion stays explicit."""
import argparse,hashlib,importlib.util,json,shutil,subprocess,sys,tempfile
from pathlib import Path
HERE=Path(__file__).parent.resolve()
V=HERE.parent
LANE=V/'portable_bodies/run.py'
W=V/'watch_storage'
SUP={'storage.mjs':W/'adapter.mjs','cli-core.mjs':V/'portable_bodies/adapter.mjs'}
spec=importlib.util.spec_from_file_location('reopen_lane',LANE)
lane=importlib.util.module_from_spec(spec);spec.loader.exec_module(lane)
def run(up,cli,probe):
    if sys.platform not in ('darwin','linux'):raise ValueError('POSIX replay only: no Windows validator')
    pinned=lane.pinned_tests(up,lane.PIN,('db-reopen-on-replace',))
    content=pinned['db-reopen-on-replace']
    declared=json.loads(subprocess.check_output(['node',HERE/'sites.cjs',up],input=content))
    ids={(x['file'],x['title']) for x in declared if x['gate']!='windowsOnly'}
    if len(declared)!=6 or len(ids)!=5:raise ValueError('unexpected pinned archive declaration scope')
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);f=base/'codeweave';p=base/'storage-probe'
        for src,dst in [(cli,f),(probe,p),(W/'supervise.py',base/'supervise.py')]:shutil.copy2(src,dst)
        opts=dict(pattern='.',expected_count=5,require_assertions=True,alias_names=('../src/db','../src/directory','../src/index'),support_modules=SUP,adapter_path=HERE/'adapter.mjs')
        a=lane.lane(base,up,f,False,pinned,**opts);b=lane.lane(base,up,f,True,pinned,**opts)
        if set(a)!=ids or set(b)!=ids or pinned!=lane.pinned_tests(up,lane.PIN,tuple(pinned)):raise ValueError('missing or extra case')
        rows=[]
        for i in declared:
            key=i['file'],i['title']
            rows.append({**i,'reference':a.get(key),'native':b.get(key),'platform_skipped':key not in ids})
        return dict(upstream=lane.PIN,platform=sys.platform,binary_sha256=lane.digest(f),reader_probe_sha256=lane.digest(p),source_sha256=hashlib.sha256(content).hexdigest(),
                    harness_sha256={str(x.relative_to(V)):lane.digest(x) for x in [LANE,*SUP.values(),W/'supervise.py',HERE/'sites.cjs',HERE/'adapter.mjs',Path(__file__).resolve()]},
                    scope='Six unchanged declarations: five applicable on this POSIX host. One Windows-only gate is not run or credited. Real local SDK handle and native CLI, not an HTTP authorization to change databases.',cases=rows)
if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ['upstream','binary','probe','out']:parser.add_argument('--'+name,required=True,type=Path)
    opt=parser.parse_args();d=run(opt.upstream.resolve(),opt.binary.resolve(),opt.probe.resolve());opt.out.write_text(json.dumps(d,indent=2)+'\n')
    for k in ('reference','native'):print(k,sum(1 for c in d['cases'] if (c[k] or {}).get('status')=='passed'),'/5; one Windows-only skipped')
    if any((c[k] or {}).get('status')!='passed' for k in ('reference','native') for c in d['cases'] if not c['platform_skipped']):raise SystemExit(1)
