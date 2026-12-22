#!/usr/bin/env python3
"""Replay the complete unchanged local Git topology suite against reference and native CLI/stdio."""
import argparse,hashlib,importlib.util,json,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
V=HERE.parent
LANE=V/'portable_bodies/run.py'
spec=importlib.util.spec_from_file_location('worktree_lane',LANE)
lane=importlib.util.module_from_spec(spec);spec.loader.exec_module(lane)
GROUPS={'detectWorktreeIndexMismatch (issue #155)':7,
        'worktree mismatch surfaces on hot read tools (issue #155)':4,
        'worktree mismatch verdict re-resolves when the index root changes (issue #926)':1,
        'detectWorktreeIndexMismatch — nested repos covered by the parent index (#1031, #1033)':4}
LINES={74,81,86,92,96,102,108,157,167,173,181,254,334,343,349,358}
def run(up,binary):
    pin=lane.pinned_tests(up,lane.PIN,('worktree-detection',));source=pin['worktree-detection']
    file='worktree-detection.test.ts';sites=V/'watch_storage/sites.cjs';core=V/'portable_bodies/adapter.mjs'
    rows=json.loads(subprocess.check_output(['node',sites,up],input=json.dumps({file:{'source':source.decode(),'groups':GROUPS}}).encode()))
    keys={(r['file'],r['title']):r for r in rows}
    if len(keys)!=16 or {r['line'] for r in rows}!=LINES:raise ValueError('incomplete original worktree selection')
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);pr=base/'codeweave';shutil.copy2(binary,pr)
        opts=dict(pattern='.*',expected_count=16,support_modules={'cli-core.mjs':core},require_assertions=True,
                  adapter_path=HERE/'adapter.mjs',alias_names=('../src/index','../src/sync/worktree','../src/mcp/tools'))
        a=lane.lane(base,up,pr,False,pin,**opts);b=lane.lane(base,up,pr,True,pin,**opts)
        if set(a)!=set(keys) or set(b)!=set(keys) or pin!=lane.pinned_tests(up,lane.PIN,tuple(pin)):raise ValueError('input or execution identities changed')
        return dict(upstream=lane.PIN,source_sha256=hashlib.sha256(source).hexdigest(),binary_sha256=lane.digest(pr),
            sources={str(x.relative_to(V.parent)):lane.digest(x) for x in [LANE,core,sites,HERE/'adapter.mjs',HERE/'run.py']},
            scope='All 16 unchanged upstream bodies. Real temporary checkouts, submodule and native topology/stdio. Native PATH is empty even for first read; no subprocess or cache equivalence implied. setDefaultCodeGraph starts a new explicitly scoped local server rather than changing live archive selection. No HTTP or implicit index selection.',
            cases=[{**r,'reference':a[k],'rust':b[k]}for k,r in keys.items()])
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('upstream','binary','out'):p.add_argument('--'+n,required=True,type=Path)
    opt=p.parse_args();d=run(opt.upstream.resolve(),opt.binary.resolve());opt.out.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n')
    for k in ('reference','rust'):print(k,sum(1 for c in d['cases'] if c[k]['status']=='passed'),'/16')
    for r in d['cases']:
        if any(r[k]['status']!='passed' for k in ('reference','rust')):print(r)
    if any(c[k]['status']!='passed' for c in d['cases'] for k in ('reference','rust')):raise SystemExit(1)
