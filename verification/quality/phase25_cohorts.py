"""Rejoin the 68 source sites: only genuine paired observations add attribution."""
from collections import Counter
import json
from pathlib import Path
import subprocess

from phase14_cohorts import PIN, ROOT, VER, digest, load, require, sdict
from phase15_cohorts import verified_receipt
from phase17_cohorts import ident
from phase18_cohorts import previous_sites
from phase19_cohorts import outcome

SITES={
 'extract':{'resolution':[48,184,245,307,419,433,447,496,1576,1587,1600,1648,1659,1772,1804,1863,1891,2153,2180],'php-property-receiver-resolution':[313],'extraction':[6857,6862,6866]},
 'mcp':{'portal-code-search':[222,250,283,306,313,327,334],'portal-dashboard':[37,54,60,73,85,136,155,176,184,190,202,222,237]},
 'store':{'wal-deferral':[51,101,114,138,151,165,179,206,239,267,278,332,348,392,404,429],'bulk-window-heal':[39],'mcp-debounce-env':[22,28,35,43,50]},
 'framework':{'gin-middleware-chain':[36],'goframe':[33,130]},
}
EXPECT={'extract':42,'mcp':70,'store':67,'framework':16}
REF_ONLY_STORE={('wal-deferral.test.ts',l)for l in (151,179,239,332,348)}
WEAK={('gin-middleware-chain.test.ts',36),('goframe.test.ts',33),('goframe.test.ts',130)}
AST='quality/phase16_sites.cjs'
SUPPORT={
 'mcp':['portal_navigation/original.py','cli_entrypoints/literals.cjs','task_context/assertions.mjs','portable_bodies/run.py'],
 'store':['wal_policy25/run.py','wal_policy25/adapter.mjs','portable_bodies/run.py',AST,'watch_storage/adapter.mjs','portable_bodies/adapter.mjs','watch_storage/supervise.py'],
 'framework':[AST,'portable_bodies/run.py','framework23/adapter.mjs','goframe_signatures/run.py','portable_bodies/adapter.mjs'],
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

def bind(profile,rep,m,h):
    require(rep['upstream']==PIN,'wrong upstream')
    if profile=='extract':
        require(rep['source_sha256']==h and rep['harness_sha256']==digest((VER/'local_binding_guards/original.py').read_bytes()) and rep['selector_sha256']==digest((VER/AST).read_bytes()),'wrong extract reference inputs')
        require(rep['declarations']==23 and rep['static_expect_sites']==42 and rep['paired_native']==0,'unsupported reference helper credited')
    elif profile=='mcp':
        require(rep['suite_sha256']=={k.removesuffix('.test.ts'):v for k,v in h.items()},'wrong MCP original source')
        require(rep['harness_sha256']==sdict([VER/f for f in SUPPORT[profile]],VER),'wrong MCP harness')
    elif profile=='store':
        require(rep['suites']==h and rep['binary_sha256']==m['binary_sha256'] and rep['probe_sha256']==m['wal_maintenance_probe_sha256'],'wrong store inputs')
        require(rep['sources']==sdict([VER/f for f in SUPPORT[profile]]+[ROOT/'crates/cli/examples/wal_maintenance_probe.rs'],ROOT),'wrong store harness')
    elif profile=='framework':
        require(rep['source_sha256']==h and rep['cli_sha256']==m['binary_sha256'],'wrong framework subject')
        require(rep['transport_sha256']==sdict([VER/f for f in SUPPORT[profile]],ROOT),'wrong framework harness')

def observe(profile,cases,selected):
    seen=set();rows=[];counts=Counter()
    for c in cases:
        k=ident(c);require(k in selected and k not in seen,'unexpected or duplicate original case');seen.add(k)
        base=selected[k];require(c['expect_sites']==base['expect_sites'] and c.get('parameter_id') is None and not c.get('platform_skipped'),'wrong pinned scope')
        ref=c['reference'];nat=c['native'] if profile=='extract' else c['rust']
        row=dict(**base,reference=ref,native=nat)
        site=c['file'],c['line']
        require(outcome(ref)=='passed','selected original did not pass')
        if profile in ('extract','mcp'):
            require(ref['asserted'] is True and type(ref['observed_assertion_calls']) is int and ref['observed_assertion_calls']>0,'unasserted original')
            require(nat is None,'unsupported reference helper credited')
            reason=c.get('reason') if profile=='extract' else c.get('unpaired_reason')
            require(isinstance(reason,str) and reason.strip(),'missing reference-only reason')
            row['native_exclusion']=reason
            counts['observed_original_assertion_calls']+=ref['observed_assertion_calls']
        elif profile=='store':
            require(type(ref['assertion_calls']) is int and ref['assertion_calls']>0,'unasserted original')
            counts['observed_original_assertion_calls']+=ref['assertion_calls']
            require((nat is None)==(site in REF_ONLY_STORE) and bool(c.get('native_exclusion'))==(nat is None),'unexpected store exclusion')
            if nat is not None:
                require(type(nat['assertion_calls'])is int and nat['assertion_calls']>0,'attempted native did not assert')
                counts['observed_native_assertion_calls']+=nat['assertion_calls']
            else:row['native_exclusion']=c['native_exclusion']
        else:require(nat is not None,'missing framework native observation')
        counts['original_asserted_pass']+=1
        if nat is None:counts['reference_only']+=1
        else:
            counts['paired']+=1
            counts['native_raw_pass']+=outcome(nat)=='passed'
        rows.append(row)
    require(seen==selected.keys(),'incomplete original cohort')
    return dict(counts),rows

def measure(up,directory):
    m=load(directory/'manifest.json')
    known,whole,paired=previous_sites(directory,m)
    for n in range(18,25):
        old=load(directory/f'phase{n}-inventory.json')
        require((old['product_commit'],old['binary_sha256'],old['reference'],old['prior_ledger_sha256'])==(m['product_commit'],m['binary_sha256'],PIN,digest((directory/f'phase{n-1}-inventory.json').read_bytes())),'wrong prior inventory')
        for profile in old['profiles'].values():
            for r in profile['cases']:
                if r['native'] is not None:k=r['file'],r['line'];whole.add(k);paired.add(k)
        require((len(known),len(whole),len(paired))==(old['recognized_census'],old['whole_after'],old['any_after']),'wrong prior denominator')
    before=len(whole),len(paired);old_weak=paired-whole
    seen=set();counts=Counter();profiles={}
    for key in SITES:
        path=directory/f'p25-{key}.json';rep=verified_receipt(path,m);sel,h=select(key,up);bind(key,rep,m,h)
        ct,rows=observe(key,rep['cases'],sel);new={(x['file'],x['line'])for x in rows}
        require(new<=known and not new & (whole|seen),'overlapping or unknown source case')
        seen|=new
        executed={(x['file'],x['line'])for x in rows if x['native'] is not None}
        whole|=executed;paired|=executed;counts.update(ct)
        profiles[key]=dict(source_sha256=h,report_sha256=digest(path.read_bytes()),counts=ct,cases=rows)
    require(len(seen)==68 and seen&old_weak==WEAK,'unexpected planned domain or earlier evidence')
    require(counts['paired']==20 and counts['reference_only']==48,'wrong actual execution domain')
    return dict(reference=PIN,product_commit=m['product_commit'],binary_sha256=m['binary_sha256'],prior_ledger_sha256=digest((directory/'phase24-inventory.json').read_bytes()),recognized_census=len(known),whole_before=before[0],whole_after=len(whole),any_before=before[1],any_after=len(paired),unlinked=len(known)-len(paired),distinct_source_sites=len(seen),static_expect_sites=sum(EXPECT.values()),planned_runtime_rows=68,new_runtime_counts=dict(counts),profiles=profiles,scope='68 selected original declarations, including three prior weaker source observations. 48 explicit original-only cases (injected JavaScript scorer, renderer, collector and Promise hooks) are not paired. The fixed 24 receiver variants and 14 Go framework extraction invocations are genuine historical replays, not new declarations or invocations.')
if __name__=='__main__':
    import argparse
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('snapshot',type=Path);p.add_argument('--out',type=Path,required=True)
    arg=p.parse_args();d=measure(arg.upstream.resolve(),arg.snapshot.resolve());arg.out.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n')
