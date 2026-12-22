#!/usr/bin/env python3
"""Replay complete upstream watch lifecycle groups using production deadlines/generations."""
import argparse,hashlib,importlib.util,json,re,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
V=HERE.parent
LANE=V/'portable_bodies/run.py'
W=V/'watch_storage'
QUEUE=V.parent/'crates/cli/src/watch_queue.rs'
EXAMPLE=V.parent/'crates/cli/examples/watch_queue_probe.rs'
spec=importlib.util.spec_from_file_location('watch_pending_lane',LANE)
lane=importlib.util.module_from_spec(spec);spec.loader.exec_module(lane)
GROUPS={'FileWatcher debounced sync':2,'FileWatcher pending file tracking (#403)':4,'FileWatcher callbacks':2}
LINES={403,418,559,583,602,631,673,691}
SUP={'storage.mjs':W/'adapter.mjs','cli-core.mjs':V/'portable_bodies/adapter.mjs'}
def run(up,probe):
    pin=lane.pinned_tests(up,lane.PIN,('watcher',));src=pin['watcher'];sites=W/'sites.cjs'
    rows=json.loads(subprocess.check_output(['node',sites,up],input=json.dumps({'watcher.test.ts':{'source':src.decode(),'groups':GROUPS}}).encode()))
    keys={(r['file'],r['title']):r for r in rows}
    if len(keys)!=8 or {r['line'] for r in rows}!=LINES:raise ValueError('invalid original selection')
    pat='^(?:'+'|'.join(map(re.escape,GROUPS))+') '
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);pr=base/'storage-probe';shutil.copy2(probe,pr);shutil.copy2(W/'supervise.py',base/'supervise.py')
        opts=dict(pattern=pat,expected_count=8,support_modules=SUP,require_assertions=True,allow_watch=True,
                  adapter_path=HERE/'adapter.mjs',alias_names=('../src/index','../src/sync/watcher'))
        a=lane.lane(base,up,pr,False,pin,**opts);b=lane.lane(base,up,pr,True,pin,**opts)
        if set(a)!=set(keys) or set(b)!=set(keys) or pin!=lane.pinned_tests(up,lane.PIN,tuple(pin)):raise ValueError('lost original case or byte identity')
        return dict(upstream=lane.PIN,source_sha256=hashlib.sha256(src).hexdigest(),probe_sha256=lane.digest(pr),
            sources={str(x.relative_to(V.parent)):lane.digest(x) for x in [LANE,*SUP.values(),W/'supervise.py',sites,HERE/'adapter.mjs',HERE/'run.py',QUEUE,EXAMPLE]},
            scope='Eight unchanged Vitest bodies. Injected event and callback outcomes at fixture boundary, genuine Rust async scheduling. No OS, selective indexing, upstream JS runtime or multi-batch WAL equivalence implied.',
            cases=[{**r,'reference':a[k],'rust':b[k]}for k,r in keys.items()])
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('upstream','probe','out'):p.add_argument('--'+n,required=True,type=Path)
    opt=p.parse_args();d=run(opt.upstream.resolve(),opt.probe.resolve());opt.out.write_text(json.dumps(d,indent=2)+'\n')
    for k in ('reference','rust'):print(k,sum(1 for c in d['cases'] if c[k]['status']=='passed'),'/8')
    for r in d['cases']:
        if any(r[k]['status']!='passed' for k in ('reference','rust')):print(r)
    if any(c[k]['status']!='passed' for c in d['cases'] for k in ('reference','rust')):raise SystemExit(1)
