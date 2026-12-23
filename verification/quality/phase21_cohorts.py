"""Rebind 128 selected Phase 21 cases to immutable upstream code and native transports."""
import argparse
import json
import subprocess
from collections import Counter
from pathlib import Path
from phase14_cohorts import PIN, ROOT, VER, digest, load, require, sdict
from phase15_cohorts import verified_receipt
from phase17_cohorts import ident
from phase18_cohorts import previous_sites
from phase19_cohorts import outcome

SITES={'foundation': {'foundation': [55, 65, 80, 89, 100, 106, 110, 244, 253, 259, 284, 312, 323, 332, 420, 425, 430, 435, 440],
                'integration/full-pipeline': [93, 187, 227, 253],
                'unparseable-file-tracking': [36]},
 'framework': {'extraction': [6560, 9067],
               'frameworks': [445,
                              456,
                              468,
                              492,
                              525,
                              598,
                              630,
                              667,
                              689,
                              710,
                              728,
                              758,
                              785,
                              1440,
                              1447,
                              1471,
                              1478,
                              1536,
                              1588,
                              1597,
                              1605,
                              1755]},
 'php': {'extraction': [5411],
         'php-property-receiver-resolution': [79, 91, 104, 116, 132, 151, 166, 180, 199, 221, 240, 256, 277, 290, 313],
         'resolution': [3266, 3286, 3323, 3357]},
 'prompt': {'frontload-hook': [141, 149, 157, 164, 171, 176, 187, 196, 201, 221, 229, 237, 243, 252, 269, 284, 292, 299, 308, 313, 319, 325],
            'segment-vocab': [72, 84, 95, 110, 114]},
 'script': {'extraction': [6332,
                           8114,
                           8119,
                           8126,
                           8140,
                           8155,
                           8168,
                           8190,
                           8201,
                           8221,
                           8226,
                           8233,
                           8250,
                           8269,
                           8471,
                           8475,
                           8482,
                           8494,
                           8510,
                           8534,
                           8542,
                           8553,
                           8565,
                           8572,
                           8585,
                           9087,
                           9092,
                           9099,
                           9119,
                           9137,
                           9159,
                           9181,
                           9209]}}
WEAK=[('extraction.test.ts', 8126), ('extraction.test.ts', 8140), ('extraction.test.ts', 8155), ('extraction.test.ts', 8168), ('extraction.test.ts', 8201), ('extraction.test.ts', 8233), ('extraction.test.ts', 8250), ('extraction.test.ts', 8269), ('extraction.test.ts', 8553), ('extraction.test.ts', 8585), ('extraction.test.ts', 9099), ('extraction.test.ts', 9119), ('extraction.test.ts', 9137), ('extraction.test.ts', 9159), ('extraction.test.ts', 9181), ('extraction.test.ts', 9209)]
EXPECT={'script':103,'php':40,'framework':42,'foundation':69,'prompt':126}
LANE='portable_bodies/run.py'
AST='quality/phase16_sites.cjs'
SUPPORT={
 'script':['native_script_imports/run.py','native_script_imports/adapter.mjs','extended_bodies/select.cjs','extraction_bodies/run_extraction.py',LANE,'member_ownership/adapter.mjs','native_dialects/adapter.mjs','extraction_bodies/adapter.mjs','c_family_rules/adapter.mjs','graph_bodies/adapter.mjs','extended_bodies/graph-adapter.mjs','portable_bodies/adapter.mjs'],
 'php':[AST,LANE,'php_members21/adapter.mjs','php_members21/run.py','resolution_bodies/run.py','resolution_bodies/adapter.mjs'],
 'framework':[AST,LANE,'framework21/adapter.mjs','framework21/run.py','extended_bodies/graph-adapter.mjs','portable_bodies/adapter.mjs'],
 'foundation':[AST,LANE,'foundation_pipeline/adapter.mjs','foundation_pipeline/run.py'],
 'prompt':['prompt_intent/original.py','prompt_intent/adapter.mjs','task_context/assertions.mjs','file_views/sites.cjs',LANE]}
def select(key,up):
    rows,hashes={},{}
    for stem,lines in SITES[key].items():
        file=stem+'.test.ts'; src=subprocess.check_output(['git','-C',up,'show',f'{PIN}:__tests__/{file}'])
        hashes[file]=digest(src)
        io=json.dumps({'file':file,'lines':lines,'source':src.decode()}).encode()
        parsed=json.loads(subprocess.check_output(['node',VER/AST,up],input=io))
        require(Counter(c['line'] for c in parsed)==Counter(lines),'missing original declarations')
        for c in parsed:
            require(c['file']==file and c['expect_sites']>0 and c['condition'] is None and c['parameter_origin'] is None and ident(c) not in rows,'ambiguous or inapplicable source')
            rows[ident(c)]=c
    require(sum(c['expect_sites'] for c in rows.values())==EXPECT[key],'incorrect pinned static expectation count')
    return rows,hashes

def bind(key,report,m,sources):
    require(report['upstream']==PIN,'wrong upstream')
    fields={'script':{'cli':'binary_sha256','source':'c_family_probe_sha256','graph':'graph_probe_sha256'},
            'php':{'binary_sha256':'binary_sha256','sdk_sha256':'php_probe_sha256'},
            'framework':{'cli_sha256':'binary_sha256','sdk_sha256':'route_probe_sha256'},
            'foundation':{'binary_sha256':'binary_sha256','graph_probe_sha256':'graph_probe_sha256'},
            'prompt':{'binary_sha256':'binary_sha256','probe_sha256':'prompt_probe_sha256'}}[key]
    provided=report['probe_sha256'] if key=='script' else report
    for field,name in fields.items():
        h=m[name];require(isinstance(h,str) and len(h)==64 and all(t in '0123456789abcdef' for t in h) and provided[field]==h,'wrong native binary: '+name)
    short={k.removesuffix('.test.ts'):v for k,v in sources.items()}
    attr,expected={'script':('suite_sha256',short),'php':('suite_sha256',sources),'framework':('source_sha256',sources),'foundation':('suites',sources),'prompt':('suite_sha256',short)}[key]
    require(report[attr]==expected,'pinned test source differs')
    paths=[VER/f for f in SUPPORT[key]]
    if key=='script':paths.extend(ROOT/f for f in ['crates/extract/examples/c_family_probe.rs','crates/core/examples/graph_query_probe.rs'])
    attr={'script':'harness_sha256','php':'harness_sha256','framework':'transport_sha256','foundation':'sources','prompt':'harness_sha256'}[key]
    require(report[attr]==sdict(paths,VER if key=='prompt' else ROOT),'verification support identity differs')

def observe(key,cases,selected):
    seen=set();rows=[];counts=Counter()
    for c in cases:
        k=ident(c);require(k in selected and k not in seen,'unexpected/duplicate original case');seen.add(k)
        s=selected[k]
        require(s['expect_sites']==c['expect_sites'] and not c.get('platform_skipped') and not c.get('not_attempted'),'assertion domain changed')
        ref,nat=c['reference'],c['rust'];row=dict(**s,reference=ref,native=nat)
        original_only=(key=='php' and (s['file'],s['line'])==('php-property-receiver-resolution.test.ts',313))
        require((nat is None)==original_only,'unexpected reference-only disposition')
        for r in ([ref] if original_only else [ref,nat]):
            ok=outcome(r)=='passed'
            if key=='prompt':
                n=r.get('observed_assertion_calls');require(type(n) is int and n>=0 and r.get('asserted') is (n>0) and (not ok or n>0),'wrong runtime assertion evidence')
        if original_only:
            require(bool(c.get('reason')),'missing isolated reference-only reason')
            row['unpaired_reason']=c['reason'];counts['reference_only']+=1
        else:
            counts['paired']+=1;counts['native_raw_pass']+=nat['status']=='passed'
        counts['original_asserted_pass']+=ref['status']=='passed'
        rows.append(row)
    require(seen==selected.keys(),'incomplete original cohort')
    return dict(counts),rows
def measure(up,directory):
    m=load(directory/'manifest.json')
    known,whole,paired=previous_sites(directory,m)
    for n in (18,19,20):
        old=load(directory/f'phase{n}-inventory.json')
        require((old['product_commit'],old['binary_sha256'],old['reference'],old['prior_ledger_sha256'])==(m['product_commit'],m['binary_sha256'],PIN,digest((directory/f'phase{n-1}-inventory.json').read_bytes())),'wrong prior inventory')
        for profile in old['profiles'].values():
            for r in profile['cases']:
                if r['native'] is not None:k=r['file'],r['line'];whole.add(k);paired.add(k)
        require((len(known),len(whole),len(paired))==(old['recognized_census'],old['whole_after'],old['any_after']),'wrong prior denominator')

    before=len(whole),len(paired);old_weak=paired-whole
    seen=set();counts=Counter();profiles={}
    for key in SITES:
        path=directory/f'p21-{key}.json';r=verified_receipt(path,m);sel,h=select(key,up);bind(key,r,m,h)
        ct,rows=observe(key,r['cases'],sel);new={(x['file'],x['line']) for x in rows}
        require(new<=known and not new & (whole|seen),'overlapping or unknown source case')
        seen|=new
        executed={(x['file'],x['line'])for x in rows if x['native'] is not None}
        whole|=executed;paired|=executed;counts.update(ct)
        profiles[key]=dict(source_sha256=h,report_sha256=digest(path.read_bytes()),counts=ct,cases=rows)
    require(len(seen)==128 and seen&old_weak==set(WEAK) and counts['paired']==127 and counts['reference_only']==1,'wrong selection, prior projection or integration denominator')
    return dict(reference=PIN,product_commit=m['product_commit'],binary_sha256=m['binary_sha256'],
                prior_ledger_sha256=digest((directory/'phase20-inventory.json').read_bytes()),recognized_census=len(known),
                whole_before=before[0],whole_after=len(whole),any_before=before[1],any_after=len(paired),unlinked=len(known)-len(paired),
                distinct_source_sites=len(seen),static_expect_sites=sum(EXPECT.values()),runtime_rows=len(seen),new_runtime_counts=dict(counts),profiles=profiles,
                scope='128 original declarations including two Swift and one reference-only PHP mock matcher. 16 selected extraction declarations previously had weaker links. Neither a reference-only result nor a second projection is a newly paired declaration. Static expect sites are not dynamic assertion counts.')
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('snapshot',type=Path);p.add_argument('--out',type=Path,required=True)
    arg=p.parse_args();d=measure(arg.upstream.resolve(),arg.snapshot.resolve());arg.out.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n')
