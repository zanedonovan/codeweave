"""Join new phase-18 observations by exact upstream declaration, never by suite totals."""
import json
import subprocess
from collections import Counter
from pathlib import Path
from phase14_cohorts import PIN, VER, digest, require
from phase17_cohorts import ident

SITES = {
    'ownership': {
        'ts-field-classification': [43, 116, 143],
        'object-literal-methods': [40, 75, 94, 110, 120, 140],
        'pr19-improvements': [154, 175, 193, 208],
        'react-hoc-component': [49, 71, 109, 133],
        'lombok': [58, 112, 133, 152],
        'arkts-resolution': [41, 115, 184, 245, 293, 330, 378],
        'extraction': [193, 200],
    },
    'dynamic': {'dynamic-boundaries': [32,42,50,61,66,73,84,92,101,112,125,160,192,215,235,272,287,365,379,394]},
    'archive': {'db-perf':[62,70,79,83,96,169,201,217,244,248,254], 'sqlite-backend':[36,43], 'status-json':[64,81,90]},
    'portal': {'portal-code-search':[42,47,54,64,71,78,103,120,146,158,171,177,187,222,250,283,306,313,327,334,355,365]},
}
PORTAL_REFERENCE_ONLY = frozenset([222,250,283,306,313,327,334])

def select(name, upstream):
    rows, hashes = {}, {}
    for stem, lines in SITES[name].items():
        file = stem + '.test.ts'
        data = subprocess.check_output(['git', '-C', upstream, 'show', f'{PIN}:__tests__/{file}'])
        hashes[file] = digest(data)
        source = {'file': file, 'source': data.decode(), 'lines': lines}
        extracted = json.loads(subprocess.check_output(
            ['node', VER/'quality/phase16_sites.cjs', upstream], input=json.dumps(source).encode()))
        require(Counter(c['line'] for c in extracted) == Counter(lines), 'incomplete pinned static declarations')
        for c in extracted:
            require(c['file'] == file and c['expect_sites'] > 0 and c['condition'] is None and
                    c['parameter_origin'] is None and ident(c) not in rows, 'invalid fixed original test')
            rows[ident(c)] = c
    return rows, hashes

from phase14_cohorts import ROOT, load, sdict
from phase15_cohorts import verified_receipt
from phase16_cohorts import base_sites

SUPPORT = {
 'ownership': ['member_ownership/run.py','member_ownership/adapter.mjs','extended_bodies/select.cjs',
               'extraction_bodies/run_extraction.py','portable_bodies/run.py','native_dialects/adapter.mjs',
               'extraction_bodies/adapter.mjs','c_family_rules/adapter.mjs','graph_bodies/adapter.mjs',
               'extended_bodies/graph-adapter.mjs','portable_bodies/adapter.mjs'],
 'dynamic': ['dispatch18/adapter.mjs','dispatch18/run.py','config_navigation/adapter.mjs','portable_bodies/run.py','file_views/sites.cjs'],
 'archive': ['portable_bodies/run.py','portable_bodies/adapter.mjs','watch_storage/adapter.mjs','quality/phase16_sites.cjs',
             'watch_storage/supervise.py','batch_reads/run.py','batch_reads/status.cjs','batch_reads/adapter.mjs'],
 'portal': ['symbol_uses/original.py','symbol_uses/adapter.mjs','portable_bodies/run.py','file_views/sites.cjs'],
}
def artifacts(key, report, manifest):
    required = {'archive':{'binary_sha256':'binary_sha256','probe_sha256':'batch_probe_sha256'},
                'portal':{'binary_sha256':'binary_sha256','probe_sha256':'portal_probe_sha256'},
                'ownership':{'cli':'binary_sha256','source':'c_family_probe_sha256','graph':'graph_probe_sha256'},
                'dynamic':{'cli_sha256':'binary_sha256','sdk_sha256':'dynamic_probe_sha256'}}[key]
    values = report['probe_sha256'] if key=='ownership' else report
    for name, field in required.items():
        h = manifest.get(field)
        require(isinstance(h, str) and len(h)==64 and all(x in '0123456789abcdef' for x in h)
                and values.get(name)==h, 'unbound native artifact: '+field)

def bind(key, report, manifest, hashes, upstream):
    require(report.get('upstream')==PIN,'wrong source revision')
    artifacts(key,report,manifest)
    if key=='archive':
        package=subprocess.check_output(['git','-C',upstream,'show',f'{PIN}:package.json'])
        require(report['package_sha256']==digest(package) and report['reference_launcher_sha256']==digest((upstream/'dist/bin/codegraph.js').read_bytes()),'unbound original executable')
        require(report['suites']==hashes,'wrong batch source')
    elif key=='ownership':
        require(report['suite_sha256']=={k.removesuffix('.test.ts'):v for k,v in hashes.items()},'wrong extraction source')
    else:
        require(report['original_sha256' if key=='dynamic' else 'suite_sha256']==next(iter(hashes.values())),'wrong suite source')
    paths = [VER/s for s in SUPPORT[key]]
    if key=='ownership':paths.extend(ROOT/s for s in ('crates/extract/examples/c_family_probe.rs','crates/core/examples/graph_query_probe.rs'))
    if key=='archive':paths.append(ROOT/'crates/core/examples/batch_store_probe.rs')
    require(report['sources' if key in ('archive','dynamic') else 'harness_sha256']==sdict(paths,VER if key=='portal' else ROOT),'wrong support code')

def observe(key, cases, selected):
    seen, rows, counts = set(), [], Counter()
    for c in cases:
        k = ident(c)
        require(k in selected and k not in seen,'unexpected or duplicate invocation')
        s=selected[k]; seen.add(k)
        require(c.get('expect_sites')==s['expect_sites'] and not c.get('platform_skipped'),'wrong assertion or OS domain')
        ref,nat=c.get('reference'),c.get('rust')
        require(isinstance(ref,dict) and ref.get('status')=='passed','no successful original observation')
        reason=c.get('not_attempted')
        if key=='portal' and k[1] in PORTAL_REFERENCE_ONLY:
            require(nat is None and reason=='deferred graph expansion or popularity backend','deferred portal case falsely credited')
            counts['reference_only']+=1
        else:
            require(reason is None and isinstance(nat,dict) and nat.get('status') in ('passed','failed'),'missing native execution')
            if nat['status']=='failed':require(isinstance(nat.get('failure'),str) and nat['failure'].strip(),'no failure recorded')
            counts['paired']+=1;counts['native_raw_pass']+=nat['status']=='passed'
        rows.append(dict(**s,reference=ref,native=nat,not_attempted=reason))
    require(seen==selected.keys(),'incomplete invocation set')
    return dict(counts),rows

def previous_sites(directory, m):
    known,whole,paired=base_sites(directory,m)
    for n in (16,17):
        old=load(directory/f'phase{n}-inventory.json')
        require((old['product_commit'],old['binary_sha256'],old['reference'],old['prior_ledger_sha256'])==
                (m['product_commit'],m['binary_sha256'],PIN,digest((directory/f'phase{n-1}-inventory.json').read_bytes())),'wrong prior inventory')
        for profile in old['profiles'].values():
            for case in profile['cases']:
                if case['native'] is not None:
                    k=case['file'],case['line'];whole.add(k);paired.add(k)
        require((len(known),len(whole),len(paired))==(old['recognized_census'],old['whole_after'],old['any_after']),'prior site domain changed')
    return known,whole,paired

def measure(up, directory):
    m=load(directory/'manifest.json')
    known,whole,paired=previous_sites(directory,m);before=len(whole),len(paired)
    seen=set();counts=Counter();profiles={}
    for key in SITES:
        path=directory/f'p18-{key}.json';r=verified_receipt(path,m);sel,h=select(key,up);bind(key,r,m,h,up)
        ct,rows=observe(key,r['cases'],sel);sites={(c['file'],c['line']) for c in rows}
        require(sites<=known and not sites & (seen|whole),'unrecognized or re-counted prior/new declarations')
        seen|=sites
        for c in rows:
            if c['native'] is not None:
                k=c['file'],c['line'];whole.add(k);paired.add(k)
        counts.update(ct);profiles[key]=dict(source_sha256=h,report_sha256=digest(path.read_bytes()),counts=ct,cases=rows)
    require((len(seen),counts['paired'],counts['reference_only'])==(88,81,7),'changed applicability')
    return dict(reference=PIN,product_commit=m['product_commit'],binary_sha256=m['binary_sha256'],
                prior_ledger_sha256=digest((directory/'phase17-inventory.json').read_bytes()),recognized_census=len(known),
                whole_before=before[0],whole_after=len(whole),any_before=before[1],any_after=len(paired),unlinked=len(known)-len(paired),
                distinct_source_sites=len(seen),runtime_rows=88,new_runtime_counts=dict(counts),profiles=profiles,
                scope='32 receiver cases run again in established profiles. A fresh 47-case release-lane replay does not add declarations. Seven upstream-only portal cases are not native evidence.')

if __name__=='__main__':
    import argparse
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('upstream',type=Path);parser.add_argument('snapshot',type=Path);parser.add_argument('--out',type=Path,required=True)
    opt=parser.parse_args();d=measure(opt.upstream.resolve(),opt.snapshot.resolve());opt.out.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n')
    print({k:v for k,v in d.items() if k!='profiles'})
