"""Reconstruct selected declarations and restrained literal expansions from the pinned Vitest sources."""
from collections import Counter
import json
import subprocess
from phase14_cohorts import PIN, ROOT, VER, digest, load, require, sdict
from phase15_cohorts import verified_receipt
from phase17_cohorts import ident
from phase18_cohorts import previous_sites
from phase19_cohorts import outcome
SITES={'extract': {'strip-comments': [13,
                                20,
                                31,
                                37,
                                44,
                                52,
                                58,
                                68,
                                76,
                                83,
                                91,
                                99,
                                106,
                                114,
                                122,
                                130,
                                137],
             'strip-cstyle-differential': [91, 94, 99, 120],
             'extraction': [4410, 4420, 4430, 4440, 4449, 6294]},
 'index': {'resolution': [534,
                          556,
                          578,
                          597,
                          645,
                          653,
                          660,
                          667,
                          677,
                          690,
                          695,
                          701,
                          707,
                          721,
                          2809,
                          3226],
           'extraction': [5908, 5935, 5962, 6373, 6408, 6438]},
 'store': {'census': [28, 38, 44, 54, 88, 94, 100, 128],
           'generated-detection': [21, 32, 37, 48],
           'include-config': [253, 263],
           'extension-mapping': [30, 38, 43],
           'foundation': [463, 468, 475, 485, 492, 500, 513]},
 'framework': {'rn-event-channel': [31, 81, 134],
               'expo-modules': [104, 163],
               'fabric-view': [74],
               'react-native-bridge': [313],
               'vue-store-extraction': [34, 122],
               'vuex-dispatch-synthesizer': [36],
               'pinia-store-synthesizer': [32, 95],
               'redux-thunk-synthesizer': [33, 91],
               'rtk-query-synthesizer': [37, 168],
               'frameworks-integration': [123, 1055],
               'extraction': [6480, 6523],
               'bounded-framework-ids': [25, 37, 45]},
 'mcp': {'integration/mcp-input-limits': [52, 57, 64, 71, 78, 85, 95, 102, 109],
         'mcp-require-project-path': [43, 50, 64, 71, 99, 105],
         'mcp-unindexed': [121, 139, 149, 178, 210, 222, 231, 263]}}

EXPECT={'extract':57,'index':45,'store':93,'framework':85,'mcp':56}
PARAMETERS={('strip-cstyle-differential.test.ts',91):22,('strip-cstyle-differential.test.ts',94):22,('foundation.test.ts',475):8}
def select(key,up):
    rows,hashes={},{}
    sites={}
    for stem,lines in SITES[key].items():
        file=stem+'.test.ts'; src=subprocess.check_output(['git','-C',up,'show',f'{PIN}:__tests__/{file}'])
        hashes[file]=digest(src)
        for parameterized,selector in [(True,'phase22_parameters.cjs'),(False,'phase16_sites.cjs')]:
            wanted=[l for l in lines if ((file,l) in PARAMETERS)==parameterized]
            if not wanted:continue
            io=json.dumps({'file':file,'lines':wanted,'source':src.decode()}).encode()
            parsed=json.loads(subprocess.check_output(['node',VER/'quality'/selector,up],input=io))
            require(Counter(c['line'] for c in parsed)==Counter({l:PARAMETERS.get((file,l),1) for l in wanted}),'wrong source/parameter domain')
            for c in parsed:
                site=file,c['line'];wanted_condition='posix' if site==('mcp-unindexed.test.ts',231) else None
                require(c['file']==file and c['expect_sites']>0 and c['condition']==wanted_condition and (c['parameter_origin'] is not None)==parameterized and ident(c) not in rows,'ambiguous or inapplicable source')
                rows[ident(c)]=c;sites[site]=c['expect_sites']
    require(sum(sites.values())==EXPECT[key],'incorrect pinned static expectation count')
    return rows,hashes

WEAK=[('expo-modules.test.ts', 104),
 ('expo-modules.test.ts', 163),
 ('fabric-view.test.ts', 74),
 ('frameworks-integration.test.ts', 123),
 ('frameworks-integration.test.ts', 1055),
 ('pinia-store-synthesizer.test.ts', 32),
 ('pinia-store-synthesizer.test.ts', 95),
 ('react-native-bridge.test.ts', 313),
 ('redux-thunk-synthesizer.test.ts', 33),
 ('redux-thunk-synthesizer.test.ts', 91),
 ('rn-event-channel.test.ts', 31),
 ('rn-event-channel.test.ts', 81),
 ('rn-event-channel.test.ts', 134),
 ('rtk-query-synthesizer.test.ts', 37),
 ('rtk-query-synthesizer.test.ts', 168),
 ('vue-store-extraction.test.ts', 34),
 ('vue-store-extraction.test.ts', 122),
 ('vuex-dispatch-synthesizer.test.ts', 36)]
LANE='portable_bodies/run.py'
AST='quality/phase16_sites.cjs'
SUPPORT={
 'mcp':['mcp_scope/'+s for s in ('original.py','adapter.mjs','ordered.py','launcher.cjs','sites.cjs')]+['task_context/assertions.mjs',LANE],
 'index':['explicit_imports22/run.py','explicit_imports22/adapter.mjs','php_members21/adapter.mjs',AST,LANE,'resolution_bodies/run.py','resolution_bodies/adapter.mjs'],
 'extract':['source_masks22/'+s for s in ('run.py','adapter.mjs','subjects.cjs','baseline.rs')]+['extraction_bodies/run_extraction.py',LANE,'member_ownership/adapter.mjs','native_dialects/adapter.mjs','extraction_bodies/adapter.mjs','c_family_rules/adapter.mjs','graph_bodies/adapter.mjs','extended_bodies/graph-adapter.mjs','portable_bodies/adapter.mjs'],
 'store':['corpus22/run.py','corpus22/adapter.mjs',LANE,AST,'quality/phase22_parameters.cjs'],
 'framework':['framework22/run.py','framework22/adapter.mjs',LANE,AST,'portable_bodies/adapter.mjs','extended_bodies/graph-adapter.mjs'],
}
def bind(key,report,m,sources):
    require(report['upstream']==PIN,'wrong upstream')
    fields={'mcp':{'binary_sha256':'binary_sha256'},'index':{'binary_sha256':'binary_sha256','sdk_sha256':'imports_probe_sha256'},
            'store':{'binary_sha256':'binary_sha256','census_probe_sha256':'census_probe_sha256'},
            'framework':{'cli_sha256':'binary_sha256','sdk_sha256':'route_probe_sha256'},
            'extract':{'cli':'binary_sha256','source':'c_family_probe_sha256','graph':'graph_probe_sha256','mask':'source_mask_probe_sha256'}}[key]
    provided=({**report['probe_sha256'],'mask':report['mask_probe_sha256']} if key=='extract' else report)
    if key=='extract':require(report.get('baseline_module_sha256') is None,'historical C-only transport not accepted')
    for field,name in fields.items():
        h=m[name];require(isinstance(h,str) and len(h)==64 and all(t in '0123456789abcdef' for t in h) and provided[field]==h,'wrong native binary: '+name)
    short={k.removesuffix('.test.ts'):v for k,v in sources.items()}
    attr,expected={'mcp':('suite_sha256',short),'index':('suite_sha256',sources),'store':('suites',sources),'framework':('source_sha256',sources),'extract':('suite_sha256',short)}[key]
    require(report[attr]==expected,'pinned test source differs')
    paths=[VER/f for f in SUPPORT[key]]
    if key=='extract':paths.extend(ROOT/f for f in ['crates/extract/examples/c_family_probe.rs','crates/core/examples/graph_query_probe.rs','crates/extract/examples/source_mask.rs','crates/extract/examples/support/mask_io.rs'])
    if key=='store':paths.append(ROOT/'crates/indexer/examples/inspect_census.rs')
    attr={'mcp':'harness_sha256','index':'harness_sha256','store':'sources','framework':'transport_sha256','extract':'harness_sha256'}[key]
    require(report[attr]==sdict(paths,VER if key=='mcp' else ROOT),'verification support identity differs')
def observe(key,cases,selected):
    seen=set();rows=[];counts=Counter()
    for c in cases:
        k=ident(c);require(k in selected and k not in seen,'unexpected/duplicate original case');seen.add(k)
        s=selected[k]; require(s['expect_sites']==c['expect_sites'] and not c.get('platform_skipped') and not c.get('not_attempted'),'assertion domain changed')
        if s['parameter_origin'] is not None:
            orig=c['parameter_origin']
            require(s['parameter_id']==c['parameter_id'] and isinstance(orig,dict) and s['parameter_origin']=={k:orig.get(k) for k in ('binding','line','index')},'incorrect parameter source origin')
        ref,nat=c['reference'],c['rust'];row=dict(**s,reference=ref,native=nat)
        for w in [ref,nat]:
            ok=outcome(w)=='passed'
            if key=='mcp':
                calls=w.get('observed_assertion_calls');require(type(calls)is int and calls>=0 and w.get('asserted') is (calls>0) and (not ok or calls>0),'wrong runtime assertion evidence')
        counts['paired']+=1;counts['native_raw_pass']+=nat['status']=='passed'
        counts['original_asserted_pass']+=ref['status']=='passed'
        rows.append(row)
    require(seen==selected.keys(),'incomplete original cohort')
    return dict(counts),rows

def measure(up,directory):
    m=load(directory/'manifest.json')
    known,whole,paired=previous_sites(directory,m)
    for n in (18,19,20,21):
        old=load(directory/f'phase{n}-inventory.json')
        require((old['product_commit'],old['binary_sha256'],old['reference'],old['prior_ledger_sha256'])==(m['product_commit'],m['binary_sha256'],PIN,digest((directory/f'phase{n-1}-inventory.json').read_bytes())),'wrong prior inventory')
        for profile in old['profiles'].values():
            for r in profile['cases']:
                if r['native'] is not None:k=r['file'],r['line'];whole.add(k);paired.add(k)
        require((len(known),len(whole),len(paired))==(old['recognized_census'],old['whole_after'],old['any_after']),'wrong prior denominator')
    before=len(whole),len(paired);old_weak=paired-whole
    seen=set();counts=Counter();profiles={}
    for key in SITES:
        path=directory/f'p22-{key}.json';rep=verified_receipt(path,m);sel,h=select(key,up);bind(key,rep,m,h)
        ct,rows=observe(key,rep['cases'],sel);new={(x['file'],x['line']) for x in rows}
        require(new<=known and not new & (whole|seen),'overlapping or unknown source case')
        seen|=new
        executed={(x['file'],x['line'])for x in rows if x['native'] is not None}
        whole|=executed;paired|=executed;counts.update(ct)
        profiles[key]=dict(source_sha256=h,report_sha256=digest(path.read_bytes()),counts=ct,cases=rows)
    require(len(seen)==119 and seen&old_weak==set(WEAK) and sum(len(g['cases'])for g in profiles.values())==168,'unexpected prior evidence or selected rows')
    return dict(reference=PIN,product_commit=m['product_commit'],binary_sha256=m['binary_sha256'],
                prior_ledger_sha256=digest((directory/'phase21-inventory.json').read_bytes()),recognized_census=len(known),
                whole_before=before[0],whole_after=len(whole),any_before=before[1],any_after=len(paired),unlinked=len(known)-len(paired),
                distinct_source_sites=len(seen),static_expect_sites=sum(EXPECT.values()),runtime_rows=168,new_runtime_counts=dict(counts),profiles=profiles,
                scope='119 distinct selected declarations, including two 22-fixture loops and one eight-row literal parameter table. 18 of 119 had prior partial evidence. The 336 static assertion sites are not the runtime assertion count (one differential test runs a seeded loop).')
if __name__=='__main__':
    import argparse
    from pathlib import Path
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('snapshot',type=Path);p.add_argument('--out',type=Path,required=True)
    arg=p.parse_args();d=measure(arg.upstream.resolve(),arg.snapshot.resolve());arg.out.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n')
