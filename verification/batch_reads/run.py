#!/usr/bin/env python3
"""Replay 16 local storage/CLI cases, preserving different native storage contracts."""
import argparse,hashlib,importlib.util,json,re,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
V=HERE.parent
LANE=V/'portable_bodies/run.py'
spec=importlib.util.spec_from_file_location('batch_lane',LANE)
lane=importlib.util.module_from_spec(spec);spec.loader.exec_module(lane)
SITES={'db-perf':[62,70,79,83,96,169,201,217,244,248,254],'sqlite-backend':[36,43],'status-json':[64,81,90]}
AST=V/'quality/phase16_sites.cjs'
SUP={'cli-core.mjs':V/'portable_bodies/adapter.mjs','storage.mjs':V/'watch_storage/adapter.mjs'}
SOURCES=[LANE,*SUP.values(),AST,V/'watch_storage/supervise.py',HERE/'run.py',HERE/'status.cjs',HERE/'adapter.mjs',V.parent/'crates/core/examples/batch_store_probe.rs']
def run(up,cli,probe):
 pin=lane.pinned_tests(up,lane.PIN,tuple(SITES));all_rows=[]
 for f,lines in SITES.items():
    inp={'file':f+'.test.ts','source':pin[f].decode(),'lines':lines}
    rows=json.loads(subprocess.check_output(['node',AST,up],input=json.dumps(inp).encode()))
    if sorted(r['line'] for r in rows)!=sorted(lines):raise ValueError('unexpected original sites')
    all_rows.extend(rows)
 keys={(r['file'],r['title']) for r in all_rows}
 if len(keys)!=16:raise ValueError('unexpected selection')
 pat='^(?:'+'|'.join(re.escape(r['title']) for r in all_rows)+')$'
 package=subprocess.check_output(['git','-C',up,'show',lane.PIN+':package.json'])
 with tempfile.TemporaryDirectory() as work:
    base=Path(work);pr=base/'storage-probe';exe=base/'codeweave';shutil.copy2(cli,exe);shutil.copy2(probe,pr)
    shutil.copyfile(V/'watch_storage/supervise.py',base/'supervise.py')
    for mode in ('reference','native'):
        d=base/mode;d.mkdir();(d/'package.json').write_bytes(package)
        if mode=='reference':(d/'dist').symlink_to(up/'dist',target_is_directory=True)
        else:
            (d/'dist/bin').mkdir(parents=True)
            # Pinned package.type=module: nested explicit CommonJS launcher only.
            (d/'dist/bin/package.json').write_text('{"type":"commonjs"}')
            shutil.copyfile(HERE/'status.cjs',d/'dist/bin/codegraph.js')
    opts=dict(pattern=pat,expected_count=16,support_modules=SUP,require_assertions=True,adapter_path=HERE/'adapter.mjs',
              alias_names=('../src/db/queries','../src/db/migrations','../src/db','../src/index','../src'))
    a=lane.lane(base,up,exe,False,pin,**opts);b=lane.lane(base,up,exe,True,pin,**opts)
    if set(a)!=keys or set(b)!=keys or pin!=lane.pinned_tests(up,lane.PIN,tuple(pin)):raise ValueError('suite changed')
    return dict(upstream=lane.PIN,binary_sha256=lane.digest(exe),probe_sha256=lane.digest(pr),package_sha256=hashlib.sha256(package).hexdigest(),
        reference_launcher_sha256=lane.digest(up/'dist/bin/codegraph.js'),sources={str(x.relative_to(V.parent)):lane.digest(x) for x in SOURCES},
        suites={f+'.test.ts':hashlib.sha256(v).hexdigest() for f,v in pin.items()},cases=[{**r,'reference':a[(r['file'],r['title'])],'rust':b[(r['file'],r['title'])]} for r in all_rows])
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('upstream','cli','probe','out'):p.add_argument('--'+n,required=True,type=Path)
 opt=p.parse_args();d=run(opt.upstream.resolve(),opt.cli.resolve(),opt.probe.resolve());opt.out.write_text(json.dumps(d,indent=2)+'\n')
 for k in ('reference','rust'):print(k,sum(1 for c in d['cases'] if c[k]['status']=='passed'),'/16')
 for r in d['cases']:
    if any(r[k]['status']!='passed' for k in ('reference','rust')):print(r['line'],r['title'],r['reference'],r['rust'])
 if any(c['reference']['status']!='passed' for c in d['cases']):raise SystemExit(1)
