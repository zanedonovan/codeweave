"""Rejoin the exact 99 fixed source sites: only 16 were previously unlinked."""
from collections import Counter
import json
from pathlib import Path
import subprocess
from phase14_cohorts import PIN,ROOT,VER,digest,load,require,sdict
from phase15_cohorts import verified_receipt
from phase17_cohorts import ident
from phase18_cohorts import previous_sites
from phase19_cohorts import outcome

SITES={
 'extract':{'arkts-resolution':[41,115,184,245,293,330,378],'extraction':[10897,10931,10939,10950,10958,10970,11018,11023,11035,11063,11090,11095,11100,11109,11122,11157]},
 'index':{'extraction':[5193,5272,5738,5781,5819,5861,6196,6224,8747,8764,8782,8802,8828,8845,8865,8893,8911]},
 'framework':{'vue-store-extraction':[34,122],'vuex-dispatch-synthesizer':[36],'pinia-store-synthesizer':[32,95],'redux-thunk-synthesizer':[33,91],'rtk-query-synthesizer':[37,168],'frameworks-integration':[1055,327,408,475,539,637,695,713,877],'spring-event-synthesizer':[39,121]},
 'store':{'foundation':[80,100,118,130,140,149,323,332,399,420,425,430,435,440],'status-json':[64,81,90,121,140]},
 'mcp':{'mcp-catchup-gate':[61,74,90,107,121,152,172],'mcp-staleness-banner':[101,133,155,173,192,196,210]},
 'mcp-repeat':{'mcp-stale-slice':[132,149,165,178,193,214]},
}
EXPECT={'extract':69,'index':43,'framework':102,'store':43,'mcp':40,'mcp-repeat':20}
NEW={(f+'.test.ts',l)for f,ls in SITES['mcp'].items()for l in ls}|{('status-json.test.ts',121),('status-json.test.ts',140)}
REF_ONLY_STORE={('status-json.test.ts',140)}
AST='quality/phase16_sites.cjs'
SUPPORT={
 'extract':['arkts_navigation/run.py','member_ownership/adapter.mjs',AST,'extraction_bodies/run_extraction.py','portable_bodies/run.py','native_dialects/adapter.mjs','extraction_bodies/adapter.mjs','c_family_rules/adapter.mjs','graph_bodies/adapter.mjs','extended_bodies/graph-adapter.mjs','portable_bodies/adapter.mjs'],
 'index':['providers26/replay.py','extended_bodies/select.cjs','extraction_bodies/run_extraction.py','portable_bodies/run.py','extraction_bodies/adapter.mjs','c_family_rules/adapter.mjs','graph_bodies/adapter.mjs','extended_bodies/graph-adapter.mjs','portable_bodies/adapter.mjs','native_dialects/adapter.mjs','import_bindings/adapter.mjs'],
 'framework':['rtk_java_local/run.py',AST,'portable_bodies/run.py','framework22/adapter.mjs','mybatis_variants/adapter.mjs','framework23/adapter.mjs','extended_bodies/graph-adapter.mjs','portable_bodies/adapter.mjs'],
 'store':['repository_lifecycle26/run.py','repository_lifecycle26/adapter.mjs','portable_bodies/run.py',AST,'watch_storage/adapter.mjs','portable_bodies/adapter.mjs','foundation_pipeline/adapter.mjs','archive_observations/adapter.mjs','batch_reads/status.cjs','watch_storage/supervise.py'],
 'mcp':['watch_receipts/original.py','cli_entrypoints/literals.cjs','task_context/assertions.mjs','portable_bodies/run.py'],
}
def select(profile,up):
    rows={};hashes={}
    for stem,lines in SITES[profile].items():
        file=stem+'.test.ts';src=subprocess.check_output(['git','-C',up,'show',f'{PIN}:__tests__/{file}'])
        hashes[file]=digest(src)
        doc=json.loads(subprocess.check_output(['node',VER/AST,up],input=json.dumps(dict(file=file,source=src.decode(),lines=lines)).encode()))
        require(sorted(c['line']for c in doc)==sorted(lines),'incorrect pinned declarations')
        for c in doc:
            k=ident(c);require(k not in rows and c['file']==file,'duplicate/foreign source identity')
            require(c['condition'] is None and c['parameter_id'] is None and c['parameter_origin'] is None,'unexpected runtime parameter')
            rows[k]=c
    require(sum(c['expect_sites']for c in rows.values())==EXPECT[profile],'incorrect static expect count')
    require(len(rows)==sum(map(len,SITES[profile].values())),'wrong runtime domain')
    return rows,hashes

def bind(profile,rep,m,h,prior):
    require(rep['upstream']==PIN,'wrong upstream')
    if profile in ('extract','index'):
        artifacts=rep['probe_sha256']
        require(artifacts=={'cli':m['binary_sha256'],'source':m['c_family_probe_sha256' if profile=='extract' else 'extraction_probe_sha256'],'graph':m['graph_probe_sha256']},'wrong active CLI/probes')
        paths=[VER/f for f in SUPPORT[profile]]
        if profile=='extract':
            require(rep['suite_sha256']=={k.removesuffix('.test.ts'):v for k,v in h.items()} and rep['legacy'] is False,'wrong archive input')
            paths.extend(ROOT/f for f in ['crates/extract/examples/c_family_probe.rs','crates/core/examples/graph_query_probe.rs'])
        else:
            require(rep['source_sha256']==h['extraction.test.ts'] and rep['new_declaration_sites']==0,'wrong repeat input')
            require(rep['prior_sha256']=={k:digest((prior/k).read_bytes())for k in ('p16-native.json','p15-imports.json')},'wrong old comparison input')
        require(rep['harness_sha256']==sdict(paths,ROOT),'wrong source/graph harness')
    elif profile=='framework':
        require(rep['source_sha256']==h and rep['cli_sha256']==m['binary_sha256'],'wrong framework subject')
        require(rep['transport_sha256']==sdict([VER/f for f in SUPPORT[profile]],ROOT),'wrong framework harness')
    elif profile=='store':
        require(rep['suites']==h and rep['binary_sha256']==m['binary_sha256'] and rep['probe_sha256']==m['archive_observation_probe_sha256'] and rep['graph_probe_sha256']==m['graph_probe_sha256'],'wrong store inputs')
        require(rep['sources']==sdict([VER/f for f in SUPPORT[profile]]+[ROOT/'crates/cli/examples/archive_observation_probe.rs',ROOT/'crates/core/examples/graph_query_probe.rs'],ROOT),'wrong store harness')
    elif profile=='mcp':
        require(rep['suite_sha256']=={k.removesuffix('.test.ts'):v for k,v in h.items()},'wrong MCP original source')
        require(rep['harness_sha256']==sdict([VER/f for f in SUPPORT[profile]],VER),'wrong MCP harness')
    else:
        require(rep['binary_sha256']==m['binary_sha256'] and rep['source_sha256'].get('mcp-stale-slice')==h['mcp-stale-slice.test.ts'],'wrong stale replay subject')
        require(rep['adapter_sha256']==digest((VER/'config_navigation/adapter.mjs').read_bytes()) and rep['runner_sha256']==digest((VER/'config_navigation/original.py').read_bytes()) and rep['lane_sha256']==digest((VER/'portable_bodies/run.py').read_bytes()),'wrong stale replay harness')

def observe(profile,cases,selected):
    seen=set();rows=[];counts=Counter()
    for c in cases:
        k=ident(c);require(k in selected and k not in seen,'unexpected or duplicate original case');seen.add(k)
        base=selected[k];require(c['expect_sites']==base['expect_sites'] and c.get('parameter_id') is None and not c.get('platform_skipped'),'wrong pinned scope')
        ref=c['reference'];nat=c['rust'];row=dict(**base,reference=ref,native=nat)
        site=c['file'],c['line']
        require(outcome(ref)=='passed','selected original did not pass')
        if profile=='mcp':
            require(ref['asserted'] is True and type(ref['observed_assertion_calls']) is int and ref['observed_assertion_calls']>0,'unasserted original')
            require(nat is None and bool(c.get('unpaired_reason')),'unsupported reference helper credited')
            row['native_exclusion']=c['unpaired_reason']
            counts['observed_original_assertion_calls']+=ref['observed_assertion_calls']
        elif profile=='store':
            require(type(ref['assertion_calls']) is int and ref['assertion_calls']>0,'unasserted original')
            counts['observed_original_assertion_calls']+=ref['assertion_calls']
            require((nat is None)==(site in REF_ONLY_STORE) and bool(c.get('native_exclusion'))==(nat is None),'unexpected store exclusion')
            if nat is not None:
                require(type(nat['assertion_calls'])is int and nat['assertion_calls']>0,'attempted native did not assert')
                counts['observed_native_assertion_calls']+=nat['assertion_calls']
            else:row['native_exclusion']=c['native_exclusion']
        else:require(nat is not None,'missing repeat native observation')
        counts['original_asserted_pass']+=1
        if nat is None:counts['reference_only']+=1
        else:
            counts['paired']+=1
            counts['native_raw_pass']+=outcome(nat)=='passed'
        rows.append(row)
    require(seen==selected.keys(),'incomplete original cohort')
    return dict(counts),rows

def store_new(full,subset):
    require(subset['full_receipt_sha256']==digest(full.read_bytes()),'unbound new store subset')
    original=load(full);want=[c for c in original['cases'] if (c['file'],c['line']) in NEW]
    require(len(want)==2 and subset['cases']==want,'wrong new store subset')
    require({k:v for k,v in subset.items() if k not in ('cases','full_receipt_sha256')}=={k:v for k,v in original.items() if k!='cases'},'modified source receipt metadata')

def measure(up,directory,prior):
    m=load(directory/'manifest.json')
    known,whole,paired=previous_sites(directory,m)
    for n in range(18,26):
        old=load(directory/f'phase{n}-inventory.json')
        require((old['product_commit'],old['binary_sha256'],old['reference'],old['prior_ledger_sha256'])==(m['product_commit'],m['binary_sha256'],PIN,digest((directory/f'phase{n-1}-inventory.json').read_bytes())),'wrong prior inventory')
        for profile in old['profiles'].values():
            for r in profile['cases']:
                if r['native'] is not None:k=r['file'],r['line'];whole.add(k);paired.add(k)
        require((len(known),len(whole),len(paired))==(old['recognized_census'],old['whole_after'],old['any_after']),'wrong prior denominator')
    before=len(whole),len(paired);old_whole=whole.copy();old_paired=paired.copy()
    seen=set();counts=Counter();new_counts=Counter();repeat_counts=Counter();profiles={}
    subset=verified_receipt(directory/'p26-store-new.json',m)
    store_new(directory/'p26-store.json',subset)
    for key in SITES:
        path=directory/('scoped-config.json' if key=='mcp-repeat' else f'p26-{key}.json')
        rep=verified_receipt(path,m);sel,h=select(key,up);bind(key,rep,m,h,prior)
        raw=rep['cases']
        if key=='mcp-repeat':
            identities={(c['file'],c['title']):c for c in sel.values()}
            raw=[dict(**identities[(c['file'],c['title'])],reference=c['reference'],rust=c['rust'])for c in raw if c['file']=='mcp-stale-slice.test.ts' and (c['file'],c['title'])in identities]
        ct,rows=observe(key,raw,sel)
        sites={(r['file'],r['line'])for r in rows}
        require(sites<=known and not sites & seen,'overlapping or unknown source case')
        require(sites & NEW == sites-old_paired and sites-NEW <=old_whole,'planned repeat/new membership differs from prior ledger')
        seen|=sites
        for r in rows:
            k=r['file'],r['line'];nat=r['native']
            ledger=new_counts if k in NEW else repeat_counts
            ledger['original_asserted_pass']+=1
            if nat is None:ledger['reference_only']+=1
            else:
                ledger['paired']+=1;ledger['native_raw_pass']+=outcome(nat)=='passed'
                if k in NEW:whole.add(k);paired.add(k)
        counts.update(ct)
        profiles[key]=dict(source_sha256=h,report_sha256=digest(path.read_bytes()),counts=ct,cases=rows)
    require(len(seen)==99 and len(seen & NEW)==16 and len(seen-NEW)==83,'wrong planned domain')
    require(new_counts['paired']==1 and new_counts['reference_only']==15 and repeat_counts['paired']==83,'wrong attributable invocation domain')
    return dict(reference=PIN,product_commit=m['product_commit'],binary_sha256=m['binary_sha256'],prior_ledger_sha256=digest((directory/'phase25-inventory.json').read_bytes()),recognized_census=len(known),whole_before=before[0],whole_after=len(whole),any_before=before[1],any_after=len(paired),unlinked=len(known)-len(paired),distinct_source_sites=len(seen),static_expect_sites=sum(EXPECT.values()),planned_runtime_rows=99,new_distinct_source_sites=16,new_static_expect_sites=47,repeat_distinct_source_sites=83,repeat_static_expect_sites=270,new_runtime_counts=dict(new_counts),repeated_runtime_counts=dict(repeat_counts),all_selected_runtime_counts=dict(counts),profiles=profiles,scope='Sixteen previously unlinked literal source sites; only one genuine new paired attempt. The fourteen mock watcher cases and one fabricated persistent lifecycle marker remain original-only. The other 83 previously paired literal source identities are fixed replays, not new denominator credit. Repeated lifecycle cases with explicit new setup/clear use separate operational transport; unchanged historical adapters remain in the main overlap comparison.')
if __name__=='__main__':
    import argparse
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('snapshot',type=Path);p.add_argument('prior',type=Path);p.add_argument('--out',type=Path,required=True)
    arg=p.parse_args();d=measure(arg.upstream.resolve(),arg.snapshot.resolve(),arg.prior.resolve());arg.out.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n')
