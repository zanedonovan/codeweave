"""Rebind 120 previously unlinked Phase 20 cases to immutable upstream code and native transports."""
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

SITES={
 'cfml':{'extraction':[9242,9248,9277,9285,9300,9313,9328,9354,9361,9367,9378,9386,9395,9409,9426,9446,9466,9491,9500,9509,9521,9535],
         'cfml-inheritance-resolution':[61,68,77,84,93,101,110,117,124,131],'cfml-receiver-inference':[69,79,99,118,132,148,166,181]},
 'headers':{'resolution':[2871,2893,2916,2938,2961,2985,3005,3029,3052,3083,3115,3145,3171]},
 'mobile':{'react-native-bridge':[82,90,97,106,113,132,149,168,185,204,225,244,256,272,281],'expo-modules':[17,53,66,76],'fabric-view':[17,42,48]},
 'policy':{'include-config':[57,61,66,71,76,81,94,105],'exclude-config':[48,52,57,62,67,72,79,90],'extension-mapping':[67,71,76,81,86,91,96,101]},
 'search':{'identifier-segments':[18,23,28,33,40,48,54,59,65,75,81,87,92,97,102,107],'field-name-retrieval':[89,103],'explore-nl-stopword-collision':[109,120,128]}}
EXPECT={'cfml':83,'headers':25,'mobile':34,'policy':34,'search':44}
LANE='portable_bodies/run.py'
AST='quality/phase16_sites.cjs'
SUPPORT={
 'cfml':['cfml_declarations/run.py','cfml_declarations/adapter.mjs','extended_bodies/select.cjs','extraction_bodies/run_extraction.py',LANE,'member_ownership/adapter.mjs','native_dialects/adapter.mjs','extraction_bodies/adapter.mjs','c_family_rules/adapter.mjs','graph_bodies/adapter.mjs','extended_bodies/graph-adapter.mjs','portable_bodies/adapter.mjs'],
 'headers':['cpp_include_search/run.py','cpp_include_search/sites.cjs','cpp_include_search/adapter.mjs','resolution_bodies/adapter.mjs','resolution_bodies/run.py',LANE],
 'mobile':[AST,LANE,'mobile20/adapter.mjs','mobile20/run.py'],
 'policy':[AST,LANE,'project_policy/adapter.mjs','project_policy/run.py'],
 'search':['identifier_retrieval/original.py','identifier_retrieval/adapter.mjs','task_context/assertions.mjs','file_views/sites.cjs',LANE]}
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
    fields={'cfml':{'cli':'binary_sha256','source':'c_family_probe_sha256','graph':'graph_probe_sha256'},
            'headers':{'cli_sha256':'binary_sha256','sdk_sha256':'headers_probe_sha256'},
            'mobile':{'cli_sha256':'binary_sha256','sdk_sha256':'mobile_probe_sha256'},
            'policy':{'binary_sha256':'binary_sha256'},
            'search':{'binary_sha256':'binary_sha256','probe_sha256':'identifier_probe_sha256'}}[key]
    provided=report['probe_sha256'] if key=='cfml' else report
    for field,name in fields.items():
        h=m[name];require(isinstance(h,str) and len(h)==64 and all(t in '0123456789abcdef' for t in h) and provided[field]==h,'wrong native binary: '+name)
    short={k.removesuffix('.test.ts'):v for k,v in sources.items()}
    attr,expected={'cfml':('suite_sha256',short),'search':('suite_sha256',short),'headers':('suite_sha256',sources.get('resolution.test.ts')),'policy':('suites',sources),'mobile':('source_sha256',sources)}[key]
    require(report[attr]==expected,'pinned test source differs')
    paths=[VER/f for f in SUPPORT[key]]
    if key=='cfml':paths.extend(ROOT/f for f in ['crates/extract/examples/c_family_probe.rs','crates/core/examples/graph_query_probe.rs'])
    attr={'cfml':'harness_sha256','headers':'sources','mobile':'transport_sha256','policy':'sources','search':'harness_sha256'}[key]
    require(report[attr]==sdict(paths,VER if key=='search' else ROOT),'verification support identity differs')
def observe(key,cases,selected):
    seen=set();rows=[];counts=Counter()
    for c in cases:
        k=ident(c);require(k in selected and k not in seen,'unexpected/duplicate original case');seen.add(k)
        s=selected[k];require(s['expect_sites']==c['expect_sites'] and not c.get('platform_skipped') and not c.get('not_attempted'),'assertion domain changed')
        ref=c['reference']; nat=c['default'] if key=='search' else c['rust']
        row=dict(**s,reference=ref,native=nat)
        for mode,r in [('reference',ref),('default',nat)]+([('retained',c['retained'])] if key=='search' else []):
            status=outcome(r)
            if key=='search':
                n=r.get('observed_assertion_calls');require(type(n) is int and n>=0 and r.get('asserted') is (n>0) and (status!='passed' or n>0),'wrong runtime assertion evidence')
                if mode=='retained':row['alternate_retained']=r;counts['alternate_retained_pass']+=status=='passed'
        counts['paired']+=1;counts['native_raw_pass']+=nat['status']=='passed';counts['original_asserted_pass']+=ref['status']=='passed'
        rows.append(row)
    require(seen==selected.keys(),'incomplete original cohort')
    return dict(counts),rows
def measure(up,directory):
    m=load(directory/'manifest.json')
    known,whole,paired=previous_sites(directory,m)
    for n in (18,19):
        old=load(directory/f'phase{n}-inventory.json')
        require((old['product_commit'],old['binary_sha256'],old['reference'],old['prior_ledger_sha256'])==(m['product_commit'],m['binary_sha256'],PIN,digest((directory/f'phase{n-1}-inventory.json').read_bytes())),'wrong prior inventory')
        for profile in old['profiles'].values():
            for r in profile['cases']:
                if r['native'] is not None:k=r['file'],r['line'];whole.add(k);paired.add(k)
        require((len(known),len(whole),len(paired))==(old['recognized_census'],old['whole_after'],old['any_after']),'wrong prior denominator')
    before=len(whole),len(paired)
    seen=set();counts=Counter();profiles={}
    for key in SITES:
        path=directory/f'p20-{key}.json';r=verified_receipt(path,m);sel,h=select(key,up);bind(key,r,m,h)
        ct,rows=observe(key,r['cases'],sel);new={(x['file'],x['line']) for x in rows}
        require(new<=known and not new & (paired|whole|seen),'overlapping or unknown source case')
        seen|=new;whole|=new;paired|=new;counts.update(ct)
        profiles[key]=dict(source_sha256=h,report_sha256=digest(path.read_bytes()),counts=ct,cases=rows)
    require(len(seen)==counts['paired']==120,'wrong integration denominator')
    return dict(reference=PIN,product_commit=m['product_commit'],binary_sha256=m['binary_sha256'],
                prior_ledger_sha256=digest((directory/'phase19-inventory.json').read_bytes()),recognized_census=len(known),
                whole_before=before[0],whole_after=len(whole),any_before=before[1],any_after=len(paired),unlinked=len(known)-len(paired),
                distinct_source_sites=len(seen),static_expect_sites=sum(EXPECT.values()),runtime_rows=120,new_runtime_counts=dict(counts),profiles=profiles,
                scope='One default run per case. Conditional/helper assertions can execute different numbers of times; a static expectation count is not a runtime assertion count. Retained search is a separate observation, not an additional declaration. Historical SCIP case 275 is measured only in its original cohort.')
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('snapshot',type=Path);p.add_argument('--out',type=Path,required=True)
    arg=p.parse_args();d=measure(arg.upstream.resolve(),arg.snapshot.resolve());arg.out.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n')
