#!/usr/bin/env python3
"""Replay 15 unmodified Linux watcher cases; keep native differences visible."""
import argparse,hashlib,importlib.util,json,re,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
V=HERE.parent
LANE=V/'portable_bodies/run.py'
W=V/'watch_storage'
spec=importlib.util.spec_from_file_location('watch_batch_lane',LANE)
lane=importlib.util.module_from_spec(spec);spec.loader.exec_module(lane)
GROUPS={'FileWatcher '+k:v for k,v in [('start/stop lifecycle',3),('filtering',5),('scoped sync fast path (#watcher-scoped)',3),
    ('lock contention degradation (#876)',2),('persistent sync-failure degradation (#1127)',2)]}
LINES={92,104,115,444,465,487,523,540,785,801,817,278,312,338,377}
SUP={'storage.mjs':W/'adapter.mjs','cli-core.mjs':V/'portable_bodies/adapter.mjs'}
def run(up,cli,probe):
 pin=lane.pinned_tests(up,lane.PIN,('watcher',));src=pin['watcher'];sites=W/'sites.cjs'
 rows=json.loads(subprocess.check_output(['node',sites,up],input=json.dumps({'watcher.test.ts':{'source':src.decode(),'groups':GROUPS}}).encode()))
 keys={(r['file'],r['title']):r for r in rows}
 if len(keys)!=15 or {r['line'] for r in rows}!=LINES:raise ValueError('incomplete pinned selection')
 pat='^(?:'+'|'.join(map(re.escape,GROUPS))+') '
 with tempfile.TemporaryDirectory() as work:
    base=Path(work);pr=base/'storage-probe';exe=base/'codeweave';shutil.copy2(cli,exe);shutil.copy2(probe,pr);shutil.copy2(W/'supervise.py',base/'supervise.py')
    opts=dict(pattern=pat,expected_count=15,support_modules=SUP,require_assertions=True,allow_watch=True,
                adapter_path=HERE/'adapter.mjs',alias_names=('../src/index','../src/sync/watcher'))
    a=lane.lane(base,up,exe,False,pin,**opts);b=lane.lane(base,up,exe,True,pin,**opts)
    if set(a)!=set(keys) or set(b)!=set(keys) or pin!=lane.pinned_tests(up,lane.PIN,tuple(pin)):raise ValueError('source or identities changed')
    return dict(upstream=lane.PIN,source_sha256=hashlib.sha256(src).hexdigest(),binary_sha256=lane.digest(exe),probe_sha256=lane.digest(pr),
        sources={str(x.relative_to(V.parent)):lane.digest(x) for x in [LANE,*SUP.values(),W/'supervise.py',sites,HERE/'adapter.mjs',HERE/'run.py',V.parent/'crates/cli/examples/watch_queue_probe.rs']},
        scope='Fifteen unchanged assertions-bearing Vitest bodies. Injected path events and literal callback outcomes, native subscription/metadata classification/fenced batches/real deadlines. Directory removal also queries actual SQLite graph; callback arguments alone do not prove a selective publication. Persistent failures intentionally retain recovery instead of stopping and discarding observations.',
        cases=[{**r,'reference':a[k],'rust':b[k]}for k,r in keys.items()])
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('upstream','cli','probe','out'):p.add_argument('--'+n,required=True,type=Path)
 opt=p.parse_args();d=run(opt.upstream.resolve(),opt.cli.resolve(),opt.probe.resolve());opt.out.write_text(json.dumps(d,indent=2)+'\n')
 for k in ('reference','rust'):print(k,sum(1 for c in d['cases'] if c[k]['status']=='passed'),'/15')
 for r in d['cases']:
    if any(r[k]['status']!='passed' for k in ('reference','rust')):print(r)
 if any(c['reference']['status']!='passed' for c in d['cases']):raise SystemExit(1)
