"""Join only genuine paired original bodies; keep the optional addon and diagnostics separate."""
from collections import Counter
import json
import subprocess
from phase14_cohorts import PIN, ROOT, VER, digest, load, require, sdict
from phase15_cohorts import verified_receipt
from phase17_cohorts import ident
from phase18_cohorts import previous_sites
from phase19_cohorts import outcome
SITES={
 'extract':{'kernel-tsjs-parity':[106,111,116,121,126,131,143,155,170],'kernel-ccpp-parity':[106,111,116,124,138,151,161,180],'kernel-ruby-parity':[103,112,118,132]},
 'index':{'scip-guard':[104,146,156,244,322,381,474,526,627,665,695],'symbol-parser':[13,28,36,41,48,55],'scip-phonebook':[23,48,56]},
 'store':{'source-provider':[51,64,80,92,105,112,124,135,150],'iterate-nodes-by-kind':[46,58],'foundation':[118,130,140,149,365,375,386,399]},
 'framework':{'frameworks-integration':[28,76,172,221,277,327,408,475,539,637,695,713,749,782,803,824,877,948,1002]},
 'mcp':{'explore-output-budget':[25,33,38,48,79,86,93,104,114,120,195,204,212,222,230,243,252],'explore-result-count':[84],'explore-synth-constant-endpoints':[50]},
}
EXPECT={'extract':12,'index':110,'store':42,'framework':96,'mcp':57}
WEAK={('kernel-tsjs-parity.test.ts',155),('kernel-ccpp-parity.test.ts',161),('kernel-ccpp-parity.test.ts',180),('kernel-ruby-parity.test.ts',132)} | {('frameworks-integration.test.ts',l)for l in SITES['framework']['frameworks-integration']}
REF_ONLY_MCP={('explore-output-budget.test.ts',l)for l in SITES['mcp']['explore-output-budget'] if l<195}
REF_ONLY_INDEX={('scip-guard.test.ts',l)for l in (104,146,156,322,474,526,627,695)} | {('scip-phonebook.test.ts',l)for l in (23,48,56)}
REF_ONLY_STORE={('source-provider.test.ts',l)for l in (135,150)}
AST='quality/phase16_sites.cjs'
SUPPORT={
 'index':['scip_inputs24/run.py','scip_inputs24/adapter.mjs','extended_bodies/select.cjs','portable_bodies/run.py'],
 'mcp':['curated_explore/original.py','curated_explore/adapter.mjs','cli_entrypoints/literals.cjs','task_context/assertions.mjs','portable_bodies/run.py','config_navigation/adapter.mjs'],
 'store':['archive_observations/run.py','archive_observations/adapter.mjs','portable_bodies/run.py',AST,'watch_storage/adapter.mjs','portable_bodies/adapter.mjs','watch_storage/supervise.py'],
 'framework':['mybatis_variants/run.py','mybatis_variants/adapter.mjs',AST,'portable_bodies/run.py','portable_bodies/adapter.mjs','extended_bodies/graph-adapter.mjs'],
}
def select(profile,up):
    rows,hashes,sites={}, {}, {}
    helpers=0
    for stem,lines in SITES[profile].items():
        file=stem+'.test.ts';src=subprocess.check_output(['git','-C',up,'show',f'{PIN}:__tests__/{file}'])
        hashes[file]=digest(src)
        selector='phase24_kernel_sites.cjs' if profile=='extract' else 'phase16_sites.cjs'
        doc=json.loads(subprocess.check_output(['node',VER/'quality'/selector,up],input=json.dumps(dict(file=file,source=src.decode(),lines=lines)).encode()))
        if profile=='extract':helpers+=doc['helper_expect_sites'];doc=doc['rows']
        require(set(c['line']for c in doc)==set(lines),'incorrect pinned declarations')
        for c in doc:
            k=ident(c);s=file,c['line'];require(k not in rows and c['file']==file,'duplicate/foreign source identity')
            require(c['condition']==('kernelBuilt' if profile=='extract' else None),'changed source condition')
            require(s not in sites or sites[s]==c['expect_sites'],'inconsistent expectation sites')
            rows[k]=c;sites[s]=c['expect_sites']
    require(sum(sites.values())==EXPECT[profile],'incorrect static expect site count')
    require(helpers==(15 if profile=='extract' else 0),'incorrect unique helper count')
    require(len(rows)==(31 if profile=='extract' else sum(len(v)for v in SITES[profile].values())),'wrong runtime domain')
    return rows,hashes,helpers

def original_unavailable(rep,sel):
    def keyed(rows):
        out={(x['file'],x['title']):x for x in rows}
        require(len(out)==len(rows)==len(sel) and set(out)=={(r['file'],r['title'])for r in sel.values()},'unexpected optional addon case identity')
        return out
    require(rep['original_conditional_raw_eligible']==31 and rep['original_conditional_raw_measured']==0,'unverified native addon credited')
    a=keyed(rep['rows']['gated_unchanged']);b=keyed(rep['rows']['import_only_patch']);c=keyed(rep['rows']['rust_vs_real_wasm'])
    for k in a:
        r=a[k];require(r['status'] in ('pending','skipped') and r['observed_assertions']==0 and not r['failure'],'unexpected conditional measurement')
        for r in (b[k],c[k]):
            require(r['status'] in ('passed','failed') and type(r['observed_assertions'])is int and r['observed_assertions']>=0,'wrong diagnostic result')
            if r['status']=='passed':require(r['observed_assertions']>0,'unasserted diagnostic pass')
    return {'paired':0,'unavailable_original':31},[dict(**s,reference=None,native=None,condition_status=a[s['file'],s['title']]['status'])for s in sel.values()]

def bind(profile,rep,m,h,up):
    require(rep['upstream']==PIN,'wrong upstream')
    if profile=='extract':
        short={k.removesuffix('.test.ts'):v for k,v in h.items()}
        require(rep['source_sha256']==short and rep['binary_sha256']==m['c_family_probe_sha256'],'wrong extraction inputs')
        require(rep['harness_sha256']==sdict([VER/'kernel24'/f for f in ('run.py','adapter.mjs','projection.mjs')],VER/'kernel24'),'wrong diagnostic harness')
        lock=subprocess.check_output(['git','-C',up,'show',PIN+':codegraph-kernel/Cargo.lock'])
        require(rep['lock_sha256']==digest(lock),'wrong upstream addon lock')
        tree=subprocess.check_output(['git','-C',up,'rev-parse',PIN+':__tests__/fixtures'],text=True).strip()
        require(rep['upstream_fixture_tree']==tree and rep['upstream_package_lock_sha256']==digest(subprocess.check_output(['git','-C',up,'show',PIN+':package-lock.json'])),'wrong pinned addon fixture/package tree')
        for k in ('patch_sha256','patched_addon_sha256','attestation_sha256'):
            require(rep[k]==m['kernel24_'+k],'wrong reference diagnostic artifact')
        return
    if profile=='framework':
        require(rep['source_sha256']==h and rep['cli_sha256']==m['binary_sha256'],'wrong framework subject')
        require(rep['transport_sha256']==sdict([VER/f for f in SUPPORT[profile]],ROOT),'wrong framework harness')
    elif profile=='store':
        require(rep['suites']==h and rep['binary_sha256']==m['binary_sha256'] and rep['probe_sha256']==m['archive_observation_probe_sha256'],'wrong storage inputs')
        require(rep['sources']==sdict([VER/f for f in SUPPORT[profile]]+[ROOT/'crates/cli/examples/archive_observation_probe.rs'],ROOT),'wrong storage harness')
    elif profile=='mcp':
        require(rep['suite_sha256']=={k.removesuffix('.test.ts'):v for k,v in h.items()} and rep['binary_sha256']==m['binary_sha256'],'wrong MCP subject')
        require(rep['harness_sha256']==sdict([VER/f for f in SUPPORT[profile]],VER),'wrong MCP harness')
    elif profile=='index':
        require(rep['sources']=={k.removesuffix('.test.ts'):v for k,v in h.items()} and rep['cli_sha256']==m['binary_sha256'] and rep['sdk_sha256']==m['scip_probe_sha256'],'wrong SCIP subject')
        require(rep['harness_sha256']==sdict([VER/f for f in SUPPORT[profile]],ROOT),'wrong SCIP harness')

def observe(profile,cases,selected):
    seen=set();rows=[];counts=Counter()
    for c in cases:
        k=ident(c);require(k in selected and k not in seen,'unexpected or duplicate original case');seen.add(k)
        s=selected[k];require(c['expect_sites']==s['expect_sites'] and not c.get('platform_skipped'),'wrong pinned scope')
        ref,nat=c['reference'],c['rust'];row=dict(**s,reference=ref,native=nat)
        site=c['file'],c['line']
        if profile=='index' and nat.get('status')=='reference-only':
            require(site in REF_ONLY_INDEX and nat.get('reason') and nat['reason']==c['native_exclusion'],'wrong native exclusion')
            nat=None;row['native']=None
        if profile=='store' and site in REF_ONLY_STORE:
            require(bool(c.get('native_exclusion')) and outcome(nat)=='failed','unsupported original callback/cache not genuinely failed')
            require(type(nat['assertion_calls'])is int and nat['assertion_calls']>=0,'missing raw observed native attempts')
            row['observed_unsupported_native']=nat
            nat=None;row['native']=None
        if profile=='mcp':
            require((c['retained'] is None)==(nat is None),'unexpected paired alternate retention')
            for r in [ref]+([nat,c['retained']]if nat is not None else []):
                n=r['observed_assertion_calls'];require(type(n)is int and n>=0 and r['asserted'] is (n>0) and (r['status']!='passed' or n>0),'wrong assertion reach')
        require(outcome(ref)=='passed','selected original did not pass')
        if profile=='store':require(type(ref['assertion_calls'])is int and ref['assertion_calls']>0,'unasserted original')
        counts['original_asserted_pass']+=1
        if nat is None:
            require(profile=='store' and site in REF_ONLY_STORE or profile=='index' and site in REF_ONLY_INDEX or profile=='mcp' and site in REF_ONLY_MCP,'unexpected unavailable native observation')
            require(bool(c.get('unpaired_reason') or c.get('native_exclusion')),'missing no-pair reason');counts['reference_only']+=1;rows.append(row);continue
        require(not (profile=='mcp' and site in REF_ONLY_MCP or profile=='index' and site in REF_ONLY_INDEX),'upstream-only helper credited natively')
        passed=outcome(nat)=='passed';counts['paired']+=1;counts['native_raw_pass']+=passed
        if profile in ('mcp','store'):
            field='observed_assertion_calls' if profile=='mcp' else 'assertion_calls'
            for r in (ref,nat):
                n=r[field];require(type(n)is int and n>=0 and (r['status']!='passed' or n>0),'wrong assertion reach')
            if profile=='mcp':
                opt=c['retained'];outcome(opt);n=opt[field];require(type(n)is int and n>=0 and (opt['status']!='passed' or n>0),'unasserted distinct retention lane')
        rows.append(row)
    require(seen==selected.keys(),'incomplete original cohort')
    return dict(counts),rows

def measure(up,directory):
    m=load(directory/'manifest.json')
    known,whole,paired=previous_sites(directory,m)
    for n in range(18,24):
        old=load(directory/f'phase{n}-inventory.json')
        require((old['product_commit'],old['binary_sha256'],old['reference'],old['prior_ledger_sha256'])==(m['product_commit'],m['binary_sha256'],PIN,digest((directory/f'phase{n-1}-inventory.json').read_bytes())),'wrong prior inventory')
        for profile in old['profiles'].values():
            for r in profile['cases']:
                if r['native'] is not None:k=r['file'],r['line'];whole.add(k);paired.add(k)
        require((len(known),len(whole),len(paired))==(old['recognized_census'],old['whole_after'],old['any_after']),'wrong prior denominator')
    before=len(whole),len(paired);old_weak=paired-whole
    seen=set();counts=Counter();profiles={}
    for key in SITES:
        path=directory/f'p24-{key}.json';rep=verified_receipt(path,m);sel,h,helper=select(key,up);bind(key,rep,m,h,up)
        ct,rows=original_unavailable(rep,sel)if key=='extract'else observe(key,rep['cases'],sel)
        new={(x['file'],x['line'])for x in rows}
        require(new<=known and not new & (whole|seen),'overlapping or unknown source case')
        seen|=new
        executed={(x['file'],x['line'])for x in rows if x['native'] is not None}
        whole|=executed;paired|=executed;counts.update(ct)
        profiles[key]=dict(source_sha256=h,report_sha256=digest(path.read_bytes()),counts=ct,cases=rows,unique_helper_expect_sites=helper)
    require(len(seen)==98 and seen&old_weak==set(WEAK) and sum(len(g['cases'])for g in profiles.values())==108,'unexpected planned domain or earlier evidence')
    require(counts['paired']==54 and counts['reference_only']==23 and counts['unavailable_original']==31,'wrong actual execution domain')
    return dict(reference=PIN,product_commit=m['product_commit'],binary_sha256=m['binary_sha256'],prior_ledger_sha256=digest((directory/'phase23-inventory.json').read_bytes()),recognized_census=len(known),whole_before=before[0],whole_after=len(whole),any_before=before[1],any_after=len(paired),unlinked=len(known)-len(paired),distinct_source_sites=len(seen),static_expect_sites=sum(EXPECT.values()),unique_helper_expect_sites=15,planned_runtime_rows=108,new_runtime_counts=dict(counts),profiles=profiles,scope='98 selected declarations; 23 with earlier weaker observations. 31 original optional native-addon invocations remained gated with zero assertions; neither an import-only diagnostic repair nor a Rust/WASM comparison earned raw credit. Ten renderer-helper cases are upstream-only, distinct from actual retained and default native outputs. Two Store adapter failures before any matching cache/prefetch API remain recorded as observed unsupported native outcomes, not paired attribution. The explicitly selected protocol APIs with no authentic native analogue are not guessed.')
if __name__=='__main__':
    import argparse
    from pathlib import Path
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('snapshot',type=Path);p.add_argument('--out',type=Path,required=True)
    arg=p.parse_args();d=measure(arg.upstream.resolve(),arg.snapshot.resolve());arg.out.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n')
