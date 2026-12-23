"""Rebuild phase 19's unchanged-body census from the original Git and frozen artifacts."""
import argparse
import json
import subprocess
from collections import Counter
from pathlib import Path
from phase14_cohorts import PIN, ROOT, VER, digest, load, require, sdict
from phase15_cohorts import verified_receipt
from phase17_cohorts import ident
import phase18_cohorts as prior

SITES={
 'terraform':{'extraction':[10496,10502,10509,10524,10534,10548,10560,10573,10585,10601,10612,10632,10644,10655,10671,10701,10721,10737,10770,10791,10818,10836,10847,10858,10870],
              'frameworks-integration':[1141,1237]},
 'scip':{'scip-adapter':[154,160,165,170,176,188,195,218,240,257,275,287],
         'scip-sync':[110,138,180,205,244,275,315,367], 'scip-derived-bridges':[126,134,143], 'scip-persistence':[51]},
 'scope':{'include-ignored-config':[43,47,52,57,62,67,72,78,90,111,116,127,133,139,146],'index-command':[82,100,113,154,193]},
 'context':{'context':[168,182,189,205,214,224,238,251,264,278,290,303,318,329,348,354,365]}}
LANE='portable_bodies/run.py'
SUPPORT={
 'terraform': ['terraform_declarations/run.py','terraform_declarations/adapter.mjs','extended_bodies/select.cjs','extraction_bodies/run_extraction.py',LANE,'member_ownership/adapter.mjs','native_dialects/adapter.mjs','extraction_bodies/adapter.mjs','c_family_rules/adapter.mjs','graph_bodies/adapter.mjs','extended_bodies/graph-adapter.mjs','portable_bodies/adapter.mjs'],
 'scope':[LANE,'quality/phase16_sites.cjs','project_config/run.py','project_config/launcher.cjs','project_config/adapter.mjs'],
 'context':[LANE,'task_context/original.py','task_context/adapter.mjs','task_context/assertions.mjs','file_views/sites.cjs'],
 'scip':[LANE,'scip19/run.py','scip19/adapter.mjs','file_views/sites.cjs']}
def select(key,up):
    rows,hashes={},{}
    for stem,lines in SITES[key].items():
        file=stem+'.test.ts'; src=subprocess.check_output(['git','-C',up,'show',f'{PIN}:__tests__/{file}'])
        hashes[file]=digest(src)
        io=json.dumps({'file':file,'lines':lines,'source':src.decode()}).encode()
        parsed=json.loads(subprocess.check_output(['node',VER/'quality/phase16_sites.cjs',up],input=io))
        require(Counter(c['line'] for c in parsed)==Counter(lines),'missing original declarations')
        for c in parsed:
            require(c['file']==file and c['expect_sites']>0 and c['condition'] is None and c['parameter_origin'] is None and ident(c) not in rows,'ambiguous or inapplicable source')
            rows[ident(c)]=c
    return rows,hashes

def bind(key, report, manifest, sources, up):
    require(report.get('upstream')==PIN,'wrong pinned source')
    fields={'terraform':{'cli':'binary_sha256','source':'c_family_probe_sha256','graph':'graph_probe_sha256'},
            'scip':{'cli_sha256':'binary_sha256','sdk_sha256':'scip_probe_sha256'},
            'scope':{'binary_sha256':'binary_sha256'},'context':{'binary_sha256':'binary_sha256'}}[key]
    provided=report['probe_sha256'] if key=='terraform' else report
    for field,m in fields.items():
        h=manifest[m];require(isinstance(h,str) and len(h)==64 and all(t in '0123456789abcdef' for t in h) and provided.get(field)==h,'wrong native binary: '+m)
    hashes={k.removesuffix('.test.ts'):v for k,v in sources.items()}
    if key=='context':
        require(report['suite_sha256']==sources['context.test.ts'],'context source changed')
    if key=='scope':
        pkg=subprocess.check_output(['git','-C',up,'show',f'{PIN}:package.json'])
        require(report['suites']==sources and report['package_sha256']==digest(pkg) and report['reference_launcher_sha256']==digest((up/'dist/bin/codegraph.js').read_bytes()),'reference config or CLI source changed')
    if key=='scip':
        require(report['source_sha256']==hashes and report['reference_worker_sha256']==digest((up/'dist/extraction/scip-overlay-worker.js').read_bytes()),'SCIP source/worker changed')
    if key=='terraform':require(report['suite_sha256']==hashes,'Terraform source changed')
    paths=[VER/f for f in SUPPORT[key]]
    if key=='terraform':paths.extend(ROOT/f for f in ['crates/extract/examples/c_family_probe.rs','crates/core/examples/graph_query_probe.rs'])
    attr={'terraform':'harness_sha256','scip':'transport_sha256','context':'harness_sha256','scope':'sources'}[key]
    require(report[attr]==sdict(paths,VER if key=='context' else ROOT),'unbound verifier source in '+key)
    
def outcome(r):
    require(isinstance(r,dict) and r.get('status') in ('passed','failed'),'missing native or reference result')
    if r['status']=='failed':require(isinstance(r.get('failure'),str) and r['failure'].strip(),'missing failure')
    return r['status']

def observe(key,cases,selected):
    seen=set();rows=[];counts=Counter()
    for c in cases:
        k=ident(c);require(k in selected and k not in seen,'unexpected/duplicate original case');seen.add(k)
        s=selected[k];require(s['expect_sites']==c['expect_sites'] and not c.get('platform_skipped') and not c.get('not_attempted'),'assertion domain changed')
        ref=c['reference']; nat=c['default'] if key=='context' else c['rust']
        row=dict(**s,reference=ref,native=nat)
        for mode,r in [('reference',ref),('default',nat)]+([('retained',c['retained'])] if key=='context' else []):
            status=outcome(r)
            if key=='context':
                n=r.get('observed_assertion_calls');require(type(n) is int and n>=0 and r.get('asserted') is (n>0) and (status!='passed' or n>0),'wrong runtime assertion evidence')
                if mode=='retained':row['alternate_retained']=r;counts['alternate_retained_pass']+=status=='passed'
            if mode=='reference' and status!='passed':
                require(key=='context' and k[1]==365 and n==0 and 'expected any number of assertion, but got none' in r['failure'],'unrecognized failure in reference')
        counts['paired']+=1;counts['native_raw_pass']+=nat['status']=='passed';counts['original_asserted_pass']+=ref['status']=='passed'
        rows.append(row)
    require(seen==selected.keys(),'incomplete original cohort')
    return dict(counts),rows

def measure(up,directory):
    m=load(directory/'manifest.json')
    known,whole,paired=prior.previous_sites(directory,m)
    old=load(directory/'phase18-inventory.json')
    require((old['product_commit'],old['binary_sha256'],old['reference'],old['prior_ledger_sha256'])==(m['product_commit'],m['binary_sha256'],PIN,digest((directory/'phase17-inventory.json').read_bytes())),'wrong prior inventory')
    for profile in old['profiles'].values():
        for r in profile['cases']:
            if r['native'] is not None:k=r['file'],r['line'];whole.add(k);paired.add(k)
    before=len(whole),len(paired);require(before==(old['whole_after'],old['any_after']),'wrong prior denominator')
    seen=set();counts=Counter();profiles={}
    for key in SITES:
        path=directory/f'p19-{key}.json';r=verified_receipt(path,m);sel,h=select(key,up);bind(key,r,m,h,up)
        ct,rows=observe(key,r['cases'],sel);new={(x['file'],x['line']) for x in rows}
        require(new<=known and not new & (whole|seen),'overlap with earlier paired source')
        seen|=new;whole|=new;paired|=new;counts.update(ct)
        profiles[key]=dict(source_sha256=h,report_sha256=digest(path.read_bytes()),counts=ct,cases=rows)
    require(len(seen)==counts['paired']==88,'wrong integration denominator')
    return dict(reference=PIN,product_commit=m['product_commit'],binary_sha256=m['binary_sha256'],
                prior_ledger_sha256=digest((directory/'phase18-inventory.json').read_bytes()),recognized_census=len(known),
                whole_before=before[0],whole_after=len(whole),any_before=before[1],any_after=len(paired),unlinked=len(known)-len(paired),
                distinct_source_sites=len(seen),runtime_rows=88,new_runtime_counts=dict(counts),profiles=profiles,
                scope='Context default and explicitly retained modes are separate measurements of the same 17 cases. Only the default mode contributes to the raw aggregate. The 32 receiver cases and release shards are replays, not new declarations.')
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('snapshot',type=Path);p.add_argument('--out',type=Path,required=True)
    arg=p.parse_args();d=measure(arg.upstream.resolve(),arg.snapshot.resolve());arg.out.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n')
