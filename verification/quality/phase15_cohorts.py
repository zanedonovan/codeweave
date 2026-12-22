"""Reconcile four independently measured profiles with the full prior source census."""
import argparse
import json
import re
import subprocess
from collections import Counter
from pathlib import Path
from phase14_cohorts import PIN, ROOT, VER, digest, load, observations, past_sets, require, sdict

GROUPS = {
    'imports': ['Import Extraction '+x+' imports' for x in ('Python','Rust','Go','Kotlin','C#','PHP','Ruby')] +
               ['Import / re-export dependency linking (blast-radius recall)','Python import dependency linking (blast-radius recall)',
                'Go cross-package composite literals (blast-radius recall)','Java annotations (blast-radius recall)'],
    'records': ['C# records (blast-radius recall)'],
    'worktree': ['detectWorktreeIndexMismatch (issue #155)','worktree mismatch surfaces on hot read tools (issue #155)',
        'worktree mismatch verdict re-resolves when the index root changes (issue #926)',
        'detectWorktreeIndexMismatch — nested repos covered by the parent index (#1031, #1033)'],
}
ROUTE_LINES = {235,243,251,1665,261,278,291,304,321,341,357,369,384,400,413,425,1766,1490,1498,1506,1513,1524}
COUNTS = {'imports':(53,138), 'records':(2,3),'routes':(22,45),'worktree':(16,36)}
FILES = {'imports':'extraction','records':'extraction','routes':'frameworks','worktree':'worktree-detection'}
LANE='portable_bodies/run.py'
ADAPTER='portable_bodies/adapter.mjs'
GRAPH=['graph_bodies/adapter.mjs','extended_bodies/graph-adapter.mjs',ADAPTER]
SUPPORT={
 'imports': ['import_bindings/run.py','import_bindings/adapter.mjs','extraction_bodies/run_extraction.py','extraction_bodies/adapter.mjs','extended_bodies/select.cjs',LANE,*GRAPH],
 'records': ['csharp_type_slots/records.py','csharp_type_slots/records-adapter.mjs',LANE,'extended_bodies/select.cjs',*GRAPH],
 'routes': ['framework_route_bodies/js.py','framework_route_bodies/run.py','framework_route_bodies/adapter.mjs','file_views/sites.cjs',LANE],
 'worktree':['worktree_bodies/run.py','worktree_bodies/adapter.mjs','watch_storage/sites.cjs',ADAPTER,LANE],
}
def select(key,up):
    file=FILES[key]+'.test.ts'; src=subprocess.check_output(['git','-C',up,'show',f'{PIN}:__tests__/{file}'])
    if key=='routes':
        node='file_views/sites.cjs'; req={file:src.decode()}
    else:
        node='extended_bodies/select.cjs';req={file:{'source':src.decode(),'groups':GROUPS[key]}}
    out=json.loads(subprocess.check_output(['node',VER/node,up],input=json.dumps(req).encode()))
    if key=='routes':out=[r for r in out if r['line'] in ROUTE_LINES]
    ids={(r['line'],r['title']):r for r in out}
    require(len(out)==len(ids) and (len(ids),sum(r['expect_sites']for r in out))==COUNTS[key] and
            len({r['line'] for r in out})==len(out) and all(r['file']==file and r['expect_sites']>0 for r in out),'wrong or empty pinned declaration set: '+key)
    return ids,digest(src)
def bind(key,r,m,sh):
    source={'imports':'suite_sha256','routes':'original_sha256'}.get(key,'source_sha256')
    require(r['upstream']==PIN and r.get(source)==sh,'incorrect pinned input')
    lookup={'imports':{'cli':'binary_sha256','source':'extraction_probe_sha256','graph':'graph_probe_sha256'},
      'records':{'binary_sha256':'binary_sha256','sdk_probe_sha256':'graph_probe_sha256','extract_probe_sha256':'extraction_probe_sha256'},
      'routes':{'sdk_sha256':'route_probe_sha256'},'worktree':{'binary_sha256':'binary_sha256'}}[key]
    values=r['probe_sha256'] if key=='imports' else r
    for name,field in lookup.items():
        h=m.get(field)
        require(isinstance(h,str) and re.fullmatch('[a-f0-9]{64}',h) and values.get(name)==h,'incorrect product/helper digest: '+field)
    paths=[VER/p for p in SUPPORT[key]]
    if key=='imports':paths += [ROOT/'crates/extract/examples/portable_body_probe.rs',ROOT/'crates/core/examples/graph_query_probe.rs']
    field={'imports':'harness_sha256','records':'transport_sha256'}.get(key,'sources')
    require(sdict(paths,ROOT)==r.get(field),'inconsistent complete adapter map: '+key)
def before(directory,m):
    known,whole,paired=past_sets(directory,m)
    p=load(directory/'phase14-inventory.json')
    require((p['product_commit'],p['binary_sha256'],p['reference'],p['prior_ledger_sha256'])==
            (m['product_commit'],m['binary_sha256'],PIN,digest((directory/'phase13-inventory.json').read_bytes())),'wrong prior whole-body ledger')
    for s in p['profiles'].values():
        for r in s['cases']:
            if r['native'] is not None:
                k=r['file'],r['line'];whole.add(k);paired.add(k)
    require((len(known),len(whole),len(paired))==(p['recognized_census'],p['whole_after'],p['any_after']),'prior site coverage drift')
    return known,whole,paired
def verified_receipt(path,m):
    raw=path.read_bytes()
    require(digest(raw)==m['receipts_sha256'].get(path.name),'raw receipt differs from the frozen manifest: '+path.name)
    return json.loads(raw)
def measure(up,directory):
    m=load(directory/'manifest.json')
    known,whole,paired=before(directory,m); prev=(len(whole),len(paired))
    profiles={};total=Counter()
    for key in COUNTS:
        path=directory/('p15-'+key+'.json');r=verified_receipt(path,m)
        ids,sh=select(key,up);bind(key,r,m,sh)
        ct,rows=observations(key,r,ids)
        if key=='imports':require((r['reference_pass'],r['native_pass'])==(len(rows),ct['native_raw_pass']),'summary and measured outcomes diverge')
        for s in rows:
            k=s['file'],s['line']
            require(k in known and k not in whole,'unrecognized or already counted whole declaration: '+str(k))
            whole.add(k);paired.add(k)
        profiles[key]=dict(source_sha256=sh,report_sha256=digest(path.read_bytes()),counts=ct,cases=rows)
        total.update(ct)
    return dict(reference=PIN,product_commit=m['product_commit'],binary_sha256=m['binary_sha256'],
                prior_ledger_sha256=digest((directory/'phase14-inventory.json').read_bytes()),recognized_census=len(known),
                whole_before=prev[0],whole_after=len(whole),any_before=prev[1],any_after=len(paired),unlinked=len(known)-len(paired),
                new_runtime_counts=dict(total),profiles=profiles,scope='93 distinct original assertions-bearing test declarations. Snippet recognition, stored graph navigation and checkout-specific stdio have different scopes. These counts do not prove compiler, deployment, runtime or global live-switch equivalence.')
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('snapshot',type=Path);p.add_argument('--out',type=Path,required=True)
    a=p.parse_args();d=measure(a.upstream.resolve(),a.snapshot.resolve());a.out.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n');print({k:v for k,v in d.items() if k not in ('profiles','scope')})
