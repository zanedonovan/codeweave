"""Exact pinned source sites and runtime variants for receiver, extraction, route, watcher and MCP profiles."""
import json
import subprocess
from collections import Counter
from pathlib import Path
from phase15_cohorts import before, verified_receipt
from phase14_cohorts import PIN, ROOT, VER, digest, load, require, sdict

SITES={
    'receivers':{'resolution':[1970,1989,2011,2074,2115,2558,2610,2683,2754]},
    'native':{'extraction':[3087,3117,3137,3448,3493,3521,3555,3562,3586,3624,3635,5193,5272,5603,5738,5781,5819,5861,6196,6224,6596,8324,8347,8355,8363,8392,8397,8408,8620,8634,8649]},
    'routes':{'frameworks':[848,860,873,1701,1061,1068,1078,1091,1098,1105,1728,807,814,820,1676,831,838,1688,1423,1739]},
    'watch':{'watcher':[92,104,115,444,465,487,523,540,785,801,817,278,312,338,377]},
    'mcp':{'security':[367,373,379,384,390,396,402,428,433,438,443,448,457,469],
           'mcp-tool-allowlist':[28,37,42,47,52,57,64],'mcp-tool-annotations':[52,57,65,103]}
}
def select(profile,up):
    rows={}; sources={}
    for name,lines in SITES[profile].items():
        f=name+'.test.ts'; src=subprocess.check_output(['git','-C',up,'show',f'{PIN}:__tests__/{f}'])
        sources[f]=digest(src)
        inp={'file':f,'source':src.decode(),'lines':lines}
        result=json.loads(subprocess.check_output(['node',VER/'quality/phase16_sites.cjs',up],input=json.dumps(inp).encode()))
        count=Counter(r['line'] for r in result);wanted=Counter(lines)
        if profile=='receivers':wanted.update({1970:16,2074:3,2115:1})
        require(count==wanted,'wrong original declaration or parameter count')
        for r in result:
            k=(f,r['line'],r['title']);require(k not in rows and f==r['file'] and r['expect_sites']>0,'unexpected invocation identity')
            rows[k]=r
    return rows,sources

def base_sites(directory,m):
    known,whole,paired=before(directory,m);p=load(directory/'phase15-inventory.json')
    require((p['product_commit'],p['binary_sha256'],p['reference'],p['prior_ledger_sha256'])==
       (m['product_commit'],m['binary_sha256'],PIN,digest((directory/'phase14-inventory.json').read_bytes())),'wrong prior whole-body ledger')
    for s in p['profiles'].values():
        for r in s['cases']:
            if r['native'] is not None:
                k=r['file'],r['line'];whole.add(k);paired.add(k)
    require((len(known),len(whole),len(paired))==(p['recognized_census'],p['whole_after'],p['any_after']),'prior site coverage drift')
    return known,whole,paired

LANE='portable_bodies/run.py'
ADAPTER='portable_bodies/adapter.mjs'
SOURCES={
 'receivers':[LANE,'resolution_bodies/run.py','resolution_bodies/adapter.mjs','receiver_bodies/adapter.mjs','receiver_bodies/sites.cjs','receiver_bodies/run.py'],
 'native':[LANE,ADAPTER,'extended_bodies/select.cjs','extraction_bodies/run_extraction.py','extraction_bodies/adapter.mjs','c_family_rules/adapter.mjs','graph_bodies/adapter.mjs','extended_bodies/graph-adapter.mjs','native_dialects/run.py','native_dialects/adapter.mjs'],
 'routes':[LANE,'file_views/sites.cjs','framework_route_bodies/run.py','framework_route_bodies/adapter.mjs','framework_route_bodies/rest.py'],
 'watch':[LANE,ADAPTER,'watch_storage/adapter.mjs','watch_storage/supervise.py','watch_storage/sites.cjs','watch_batches/adapter.mjs','watch_batches/run.py'],
 'mcp':[LANE,'quality/test_declarations.cjs','mcp_contracts/original.py','mcp_contracts/adapter.mjs','mcp_contracts/wire.py'],
}
def artifacts(key):
    files=[VER/f for f in SOURCES[key]]
    if key=='native':files.extend([ROOT/'crates/extract/examples/c_family_probe.rs',ROOT/'crates/core/examples/graph_query_probe.rs'])
    if key=='watch':files.append(ROOT/'crates/cli/examples/watch_queue_probe.rs')
    return sdict(files,VER if key=='mcp' else ROOT)

def bind(key,r,m,sources):
    import re
    require(r['upstream']==PIN,'wrong upstream revision')
    if key=='mcp':
        require(r.get('suite_sha256')=={k.removesuffix('.test.ts'):v for k,v in sources.items()},'wrong suite input')
    else:
        f=next(iter(sources.values()))
        require(r.get({'native':'suite_sha256','routes':'original_sha256'}.get(key,'source_sha256'))==f,'wrong upstream source hash')
    fields=({'cli':'binary_sha256','source':'c_family_probe_sha256','graph':'graph_probe_sha256'} if key=='native' else
            {'sdk_sha256':'route_probe_sha256'} if key=='routes' else
            {'binary_sha256':'binary_sha256','probe_sha256':'watch_queue_probe_sha256'} if key=='watch' else {'binary_sha256':'binary_sha256'})
    evidence=r.get('probe_sha256',{}) if key=='native' else r
    for attr,field in fields.items():
        h=m.get(field)
        require(isinstance(h,str) and re.fullmatch('[a-f0-9]{64}',h) and evidence.get(attr)==h,'wrong artifact: '+field)
    require(r.get('harness_sha256' if key in ('native','mcp') else 'sources')==artifacts(key),'wrong adapter/runner/source map: '+key)

def observe(key, data, selected):
    seen=set();rows=[];counts=Counter()
    for c in data['cases']:
        ident=c.get('file'),c.get('line'),c.get('title')
        require(ident in selected and ident not in seen,'unexpected or repeated runtime identity')
        s=selected[ident];seen.add(ident)
        if key!='mcp':require(c.get('expect_sites')==s['expect_sites'],'wrong source assertion count')
        if key=='receivers':
            require((c.get('parameter_id'),c.get('parameter_origin'))==(s['parameter_id'],s['parameter_origin']),'wrong loop row or origin')
        ref_only=(ident[:2]==('security.test.ts',402));skip=s['condition']=='windows'
        ref=c.get('reference');native=c.get('rust')
        require('reference' in c and 'rust' in c and c.get('platform_skipped',False) is skip,'missing or incorrect execution domain')
        if skip:
            require(ref is None and native is None and ident[:2]==('security.test.ts',469),'unexecuted row was credited')
            counts['platform_skipped']+=1
        else:
            require(isinstance(ref,dict) and ref.get('status')=='passed','source assertions not completed')
            if ref_only:
                require(native is None,'reference-only fixture has native observation')
                counts['reference_only']+=1
            else:
                require(isinstance(native,dict) and native.get('status') in ('passed','failed'),'native outcome missing or unknown')
                if native['status']=='failed':
                    require(isinstance(native.get('failure'),str) and native['failure'].strip(),'failed without a real observation')
                counts['paired']+=1;counts['native_raw_pass']+=native['status']=='passed'
        rows.append(dict(**s,reference=ref,native=native,platform_skipped=skip,reference_only=ref_only))
    require(seen==selected.keys(),'incomplete measured source selection')
    return dict(counts),rows

def measure(up,directory):
    m=load(directory/'manifest.json')
    known,whole,paired=base_sites(directory,m);prev=len(whole),len(paired);old=set(whole)
    profiles={};total=Counter();sites=set()
    for key in SITES:
        path=directory/('p16-'+key+'.json');r=verified_receipt(path,m);sel,src=select(key,up);bind(key,r,m,src)
        ct,rows=observe(key,r,sel);this={(s['file'],s['line']) for s in rows}
        require(this<=known and not this & (old|sites),'unrecognized or duplicate prior/profile declarations')
        sites|=this
        for row in rows:
            if row['native'] is not None:
                k=row['file'],row['line'];whole.add(k);paired.add(k)
        profiles[key]=dict(source_sha256=src,report_sha256=digest(path.read_bytes()),counts=ct,cases=rows)
        total.update(ct)
    require(len(sites)==100 and total['paired']==118 and total['reference_only']==total['platform_skipped']==1,'changed case domains')
    return dict(reference=PIN,product_commit=m['product_commit'],binary_sha256=m['binary_sha256'],prior_ledger_sha256=digest((directory/'phase15-inventory.json').read_bytes()),
        recognized_census=len(known),whole_before=prev[0],whole_after=len(whole),any_before=prev[1],any_after=len(paired),unlinked=len(known)-len(paired),
        distinct_source_sites=len(sites),runtime_rows=sum(len(v['cases']) for v in profiles.values()),new_runtime_counts=dict(total),profiles=profiles,
        scope='Original strings and expected values unchanged. Repeated dynamic titles refer to distinct literal input rows of the same original declaration. Source snippets, compiler controls, stored graph, scheduler and stdio tests exercise different interfaces. Nonmatching authority, OS, results or missing observations get no invented native credit.')

if __name__=='__main__':
    import argparse
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('upstream',type=Path);parser.add_argument('snapshot',type=Path);parser.add_argument('--out',type=Path,required=True)
    a=parser.parse_args();d=measure(a.upstream.resolve(),a.snapshot.resolve());a.out.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n')
    print({k:v for k,v in d.items() if k!='profiles'})
