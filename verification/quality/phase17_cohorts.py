"""Source-bound Linux observations. Previous receiver rows are compared, never counted twice."""
import json,re,subprocess
from collections import Counter
from pathlib import Path
import phase16_cohorts as previous
from phase15_cohorts import verified_receipt
from phase14_cohorts import PIN,ROOT,VER,digest,load,require,sdict

SITES={
 'es':{'resolution':[1610,1681,1716]},
 'declarations':{'extraction':[10897,10931,10939,10950,10958,10970,11018,11023,11035,11063,11090,11095,11100,11109,11122,11157,7311,7317,7324,7336,7347,7361,7374,7386,7399,7412,7423,7433,7442,7456,7468,7485,7498,7510,7524,7535,7548,7561,5330,6122,6668,6704,6732,6757,6791,6806,6823,6837]},
 'drupal':{'drupal':[52,67,77,89,94,99,113,124,134,140,161,171,181,193,213,239,254,269,278,293,314,331,343,360,377,402,448,479,493,555]},
 'corpus':{'security':[172,181,312,317,329,514,522,529,631,656,679],'unsafe-index-root':[29,35,41,45,55],'is-test-file':[24,31,36,47,56]},
 'context':{'context-ranking':[30,36,41,56,62,67,79,92,102,107,159,178,190],'adaptive-explore-sizing':[272,291,312,323,333,354,372,390]}}
WIN=('security.test.ts',329)
EMPTY=('unsafe-index-root.test.ts',55)
NO_ASSERT='upstream body returns before assertions on Linux'
WINDOWS='upstream Windows-only guard'
LANE='portable_bodies/run.py'
ADAPTER='portable_bodies/adapter.mjs'
FILES={
 'es':previous.SOURCES['receivers']+['local_es_calls/paired.py','quality/phase16_sites.cjs'],
 'declarations':[LANE,ADAPTER,'extended_bodies/select.cjs','extraction_bodies/run_extraction.py','native_dialects/adapter.mjs','extraction_bodies/adapter.mjs','c_family_rules/adapter.mjs','graph_bodies/adapter.mjs','extended_bodies/graph-adapter.mjs','declaration_index/run.py','declaration_index/adapter.mjs'],
 'drupal':[LANE,ADAPTER,'drupal/run.py','drupal/adapter.mjs','file_views/sites.cjs'],
 'corpus':[LANE,ADAPTER,'quality/phase16_sites.cjs','local_corpus/run.py','local_corpus/adapter.mjs'],
 'context':[LANE,'ranked_context/original.py','ranked_context/adapter.mjs','quality/test_declarations.cjs','config_navigation/adapter.mjs']}
FIELDS={'es':{'binary_sha256':'binary_sha256'},'declarations':{'cli':'binary_sha256','source':'c_family_probe_sha256','graph':'graph_probe_sha256'},
 'drupal':{'cli_sha256':'binary_sha256','sdk_sha256':'route_probe_sha256'},'corpus':{'binary_sha256':'binary_sha256','probe_sha256':'extraction_probe_sha256'},
 'context':{'binary_sha256':'binary_sha256','probe_sha256':'context_probe_sha256'}}
ident=lambda c:(c['file'],c['line'],c['title'])

def select(key,up):
    rows={};hashes={}
    for suite,lines in SITES[key].items():
        file=suite+'.test.ts';src=subprocess.check_output(['git','-C',up,'show',f'{PIN}:__tests__/{file}'])
        hashes[file]=digest(src)
        if file==EMPTY[0]:
            require(src.decode().splitlines()[55].strip()=="if (process.platform !== 'darwin' && process.platform !== 'win32') return;",'unexpected Linux early return')
        inp=dict(file=file,source=src.decode(),lines=lines)
        result=json.loads(subprocess.check_output(['node',VER/'quality/phase16_sites.cjs',up],input=json.dumps(inp).encode()))
        require(Counter(c['line'] for c in result)==Counter(lines) and all(c['file']==file and c['expect_sites']>0 and c['parameter_origin'] is None for c in result),'incomplete static identities')
        for c in result:rows[ident(c)]=c
    return rows,hashes

def bind(key,r,m,hashes):
    require(r['upstream']==PIN,'wrong source revision')
    sources=[VER/f for f in FILES[key]]
    if key=='declarations':sources.extend(ROOT/f for f in ['crates/extract/examples/c_family_probe.rs','crates/core/examples/graph_query_probe.rs'])
    if key=='corpus':sources.append(ROOT/'crates/extract/examples/portable_body_probe.rs')
    require(r.get('harness_sha256' if key in ('context','declarations') else 'sources')==sdict(sources,VER if key=='context' else ROOT),'wrong support code for '+key)
    if key=='context':require(r.get('suite_sha256')=={s.removesuffix('.test.ts'):h for s,h in hashes.items()},'wrong ranking input')
    elif key=='corpus':require(r.get('suites')==hashes and r.get('platform')=='linux','wrong corpus inputs/platform')
    else:require(r.get({'es':'source_sha256','drupal':'original_sha256','declarations':'suite_sha256'}[key])==next(iter(hashes.values())),'wrong literal suite')
    artifacts=r['probe_sha256'] if key=='declarations' else r
    for attr,field in FIELDS[key].items():
        h=m.get(field)
        require(isinstance(h,str) and re.fullmatch('[a-f0-9]{64}',h) and artifacts.get(attr)==h,'wrong artifact: '+field)

def distinct_es(full,old,new_sites):
    require(len(full['cases'])==32 and len(old['cases'])==29 and len(new_sites)==3 and full['binary_sha256']==old['binary_sha256'],'wrong receiver replay')
    by_id={ident(c):c for c in old['cases']}
    require(len(by_id)==29 and not by_id.keys() & new_sites.keys(),'receiver site collision')
    new=[];seen=set()
    for c in full['cases']:
        k=ident(c);require(k not in seen,'repeated receiver invocation');seen.add(k)
        if k in new_sites:new.append(c)
        else:
            p=by_id.get(k);require(p is not None,'unknown receiver invocation')
            for field in ('parameter_id','parameter_origin','expect_sites'):
                require(c.get(field)==p.get(field),'changed receiver parameter or source')
            for mode in ('reference','rust'):
                require(c[mode].get('status')==p[mode].get('status') and c[mode].get('first_source_frame')==p[mode].get('first_source_frame'),'independent replay disagrees on receiver outcome')
    require(seen==by_id.keys()|new_sites.keys(),'missing receiver identities')
    return new

def observe(key,cases,selected,hook=None):
    seen=set();rows=[];ct=Counter()
    for c in cases:
        k=ident(c);require(k in selected and k not in seen,'unknown or repeated case');s=selected[k];seen.add(k)
        if key!='context':require(c.get('expect_sites')==s['expect_sites'],'wrong assertion origins')
        ref,nat=c['reference'],c['rust'];site=k[:2]
        reason=c.get('not_attempted')
        if site in (WIN,EMPTY):
            require(key=='corpus' and ref is None and nat is None and reason==(WINDOWS if site==WIN else NO_ASSERT),'unexecuted credit')
            require((s['condition']=='windows')==(site==WIN),'changed platform condition')
            if site==EMPTY:
                require(isinstance(hook,dict) and (hook.get('file'),hook.get('line'))==site and all(hook.get(m)=='Error: expected any number of assertion, but got none' for m in ('reference','rust')),'missing assertion-hook evidence')
            ct['platform_skipped' if site==WIN else 'no_linux_assertions']+=1
        else:
            require(reason is None and not c.get('platform_skipped') and s['condition']!='windows','missing observed case')
            require(ref and ref.get('status')=='passed' and nat and nat.get('status') in ('failed','passed'),'invalid execution status')
            if nat['status']=='failed':require(isinstance(nat.get('failure'),str) and nat['failure'].strip(),'no failure recorded')
            ct['paired']+=1;ct['native_raw_pass']+=nat['status']=='passed'
        rows.append(dict(**s,reference=ref,native=nat,platform_skipped=site==WIN,no_linux_assertions=site==EMPTY))
    require(seen==selected.keys(),'incomplete cohort')
    return dict(ct),rows

def measure(up,directory):
    m=load(directory/'manifest.json');known,whole,paired=previous.base_sites(directory,m)
    old=load(directory/'phase16-inventory.json')
    require((old['product_commit'],old['binary_sha256'],old['prior_ledger_sha256'])==(m['product_commit'],m['binary_sha256'],digest((directory/'phase15-inventory.json').read_bytes())),'wrong prior inventory')
    for p in old['profiles'].values():
        for c in p['cases']:
            if c['native'] is not None:
                k=c['file'],c['line'];whole.add(k);paired.add(k)
    before=len(whole),len(paired);require(before==(old['whole_after'],old['any_after']),'prior site totals mismatch')
    seen=set();summary=Counter();profiles={}
    for key in SITES:
        path=directory/('p17-'+key+'.json');r=verified_receipt(path,m);sel,hashes=select(key,up);bind(key,r,m,hashes)
        cases=r['cases']
        if key=='es':
            full=verified_receipt(directory/'p17-es-full.json',m)
            bind(key,full,m,hashes)
            rows=distinct_es(full,verified_receipt(directory/'p16-receivers.json',m),sel)
            require(rows==cases and r.get('full_receipt_sha256')==m['receipts_sha256']['p17-es-full.json'],'new receiver rows not grounded in full replay')
        ct,rows=observe(key,cases,sel,r.get('no_assertion_hook'));sites={(c['file'],c['line']) for c in rows}
        require(sites<=known and not sites & (seen|whole),'unrecognized or duplicate prior/profile declarations')
        seen|=sites
        for c in rows:
            if c['native'] is not None:
                k=c['file'],c['line'];whole.add(k);paired.add(k)
        summary.update(ct);profiles[key]=dict(source_sha256=hashes,report_sha256=digest(path.read_bytes()),counts=ct,cases=rows)
    require((len(seen),summary['paired'],summary['platform_skipped'],summary['no_linux_assertions'])==(123,121,1,1),'incorrect applicability or overlap')
    return dict(reference=PIN,product_commit=m['product_commit'],binary_sha256=m['binary_sha256'],prior_ledger_sha256=digest((directory/'phase16-inventory.json').read_bytes()),recognized_census=len(known),whole_before=before[0],whole_after=len(whole),any_before=before[1],any_after=len(paired),unlinked=len(known)-len(paired),distinct_source_sites=len(seen),runtime_rows=123,repeated_receiver_controls=29,new_runtime_counts=dict(summary),profiles=profiles)

if __name__=='__main__':
    import argparse
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('upstream',type=Path);parser.add_argument('snapshot',type=Path);parser.add_argument('--out',type=Path,required=True)
    a=parser.parse_args();d=measure(a.upstream.resolve(),a.snapshot.resolve());a.out.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n')
    print({k:v for k,v in d.items() if k!='profiles'})
