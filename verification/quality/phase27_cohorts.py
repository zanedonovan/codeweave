"""Rejoin 60 previously paired declarations and all 80 actual literal/parameter rows.
Explicit Markdown and authored semantic controls are separate, never extra parity credit.
"""
from collections import Counter
import json
from pathlib import Path
import subprocess
from phase14_cohorts import PIN, ROOT, VER, digest, load, require, sdict
from phase15_cohorts import verified_receipt
from phase17_cohorts import ident
from phase18_cohorts import previous_sites
from phase19_cohorts import outcome

# Full historical profile filenames, distinct source declaration identities.
SITES={
 'p20-cfml':{'cfml-receiver-inference':[69,79,99,118,132,148,166,181]},
 'p25-receiver-repeat':{'resolution':[1970,1989,2011,2074,2115,2558,2610,2683,2754,1610,1681,1716]},
 'scoped-file':{'node-file-view':[66,76,82,90,95,102,108,116,122],'symbol-lookup':[218]},
 'p24-mcp':{'explore-output-budget':[195,204,212,222,230,243,252],'explore-result-count':[84],'explore-synth-constant-endpoints':[50]},
 'p19-scip':{'scip-adapter':[240,257,275,287],'scip-sync':[110,138,180,205,244,367],'scip-persistence':[51],'scip-derived-bridges':[134,143]},
 'scoped-sync':{'sync':[800,816,825,832]},
 'p16-watch':{'watcher':[487,785,801,817]},
}
STATIC={'p20-cfml':15,'p25-receiver-repeat':49,'scoped-file':27,'p24-mcp':20,'p19-scip':50,'scoped-sync':11,'p16-watch':12}
RUNTIME={'p20-cfml':8,'p25-receiver-repeat':32,'scoped-file':10,'p24-mcp':9,'p19-scip':13,'scoped-sync':4,'p16-watch':4}
AST='quality/phase16_sites.cjs'
FILE_AST='file_views/sites.cjs'
MODES=('reference','default_no_retain','default_retained','markdown_no_retain','markdown_retained')

def select(profile,up):
    rows={};hashes={};static={}
    for stem,lines in SITES[profile].items():
        file=stem+'.test.ts'
        src=subprocess.check_output(['git','-C',up,'show',f'{PIN}:__tests__/{file}'])
        hashes[stem]=digest(src)
        if profile=='scoped-file':
            doc=[r for r in json.loads(subprocess.check_output(['node',VER/FILE_AST,up],input=json.dumps({file:src.decode()}).encode())) if r['line'] in lines]
        else:
            doc=json.loads(subprocess.check_output(['node',VER/AST,up],input=json.dumps(dict(file=file,source=src.decode(),lines=lines)).encode()))
        require({c['line']for c in doc}==set(lines),'incorrect pinned declarations')
        for c in doc:
            k=ident(c);require(k not in rows and c['file']==file,'duplicate/foreign source identity')
            require(c.get('condition') is None,'unexpected conditional test')
            site=k[:2]
            require(c['expect_sites']>0 and static.setdefault(site,c['expect_sites'])==c['expect_sites'],'inconsistent static assertions')
            rows[k]=c
    require(len(static)==sum(map(len,SITES[profile].values())) and sum(static.values())==STATIC[profile],'wrong static scope')
    require(len(rows)==RUNTIME[profile],'wrong runtime expansion')
    return rows,hashes

def bind(profile,r,m,h):
    require(r['upstream']==PIN,'wrong upstream')
    if profile=='p20-cfml':
        require(r['probe_sha256']=={'cli':m['binary_sha256'],'source':m['c_family_probe_sha256'],'graph':m['graph_probe_sha256']},'incorrect CFML transports')
    elif profile=='p19-scip':
        require(r['cli_sha256']==m['binary_sha256'] and r['sdk_sha256']==m['scip_probe_sha256'],'wrong SCIP transports')
    else:
        require(r['binary_sha256']==m['binary_sha256'],'wrong native subject')
        if profile=='p16-watch':
            require(r['probe_sha256']==m['watch_queue_probe_sha256'],'wrong watcher probe')
    actual=r[{'p20-cfml':'suite_sha256','p25-receiver-repeat':'source_sha256','scoped-file':'original_test_sha256','p24-mcp':'suite_sha256','p19-scip':'source_sha256','scoped-sync':'inputs_sha256','p16-watch':'source_sha256'}[profile]]
    if isinstance(actual,str):
        require(len(h)==1 and actual==next(iter(h.values())),'wrong pinned suite')
    else:
        require(all(actual.get(stem)==sha for stem,sha in h.items()),'wrong pinned suite')
    return r

def observe(r,sel):
    rows={}
    sites={k[:2]for k in sel}
    for c in r['cases']:
        k=ident(c)
        if k[:2] not in sites:continue
        require(k in sel and k not in rows,'unknown/duplicate invocation')
        s=sel[k]
        require(c['expect_sites']==s['expect_sites'] and c.get('parameter_id')==s.get('parameter_id') and c.get('parameter_origin')==s.get('parameter_origin'),'changed declaration/parameter origin')
        require(not c.get('platform_skipped') and not c.get('not_attempted'),'unexecuted credit')
        require(outcome(c['reference'])=='passed','selected original failed')
        outcome(c['rust'])
        rows[k]=c
    require(rows.keys()==sel.keys(),'missing runtime identity')
    return rows

def ledger(directory,m):
    known,whole,paired=previous_sites(directory,m)
    for n in range(18,27):
        old=load(directory/f'phase{n}-inventory.json')
        require((old['product_commit'],old['binary_sha256'],old['reference'],old['prior_ledger_sha256'])==(m['product_commit'],m['binary_sha256'],PIN,digest((directory/f'phase{n-1}-inventory.json').read_bytes())),'wrong prior inventory')
        for profile in old['profiles'].values():
            for r in profile['cases']:
                if r['native'] is not None:k=r['file'],r['line'];whole.add(k);paired.add(k)
        require((len(known),len(whole),len(paired))==(old['recognized_census'],old['whole_after'],old['any_after']),'wrong historical denominator')
    return known,whole,paired

def markdown(directory,m,selected,hashes):
    path=directory/'p27-markdown.json';r=verified_receipt(path,m)
    require(r['upstream']==PIN and r['binary_sha256']==m['binary_sha256'] and r['suite_sha256']==hashes,'wrong explicit Markdown subject')
    support=['indexed_markdown/original.py','indexed_markdown/adapter.mjs','cli_entrypoints/literals.cjs',FILE_AST,'task_context/assertions.mjs','portable_bodies/run.py','indexed_markdown/native_stdio.mjs']
    require(r['harness_sha256']==sdict([VER/f for f in support],VER),'wrong explicit Markdown harness')
    seen=set();counts={mode:Counter()for mode in MODES}
    for c in r['cases']:
        key=ident(c);require(key in selected and key not in seen and c['expect_sites']==selected[key]['expect_sites'],'wrong Markdown invocation')
        seen.add(key)
        for mode in MODES:
            obs=c[mode];status=outcome(obs);assertions=obs.get('observed_assertion_calls')
            require(type(assertions)is int and assertions>=0 and obs['asserted']==(assertions>0),'wrong observed assertion count')
            require(status!='passed' or assertions>0,'unasserted success')
            require(mode!='reference' or status=='passed','original failed')
            counts[mode]['executed']+=1;counts[mode]['passed']+=status=='passed';counts[mode]['assertion_calls']+=assertions
    require(seen==selected.keys() and r['counts']==counts,'incomplete or inconsistent Markdown lane')
    return dict(report_sha256=digest(path.read_bytes()),counts={k:dict(v)for k,v in counts.items()},new_declaration_sites=0)

def measure(up,directory,prior,extra=True,receiver_repeat_prior=None):
    m=load(directory/'manifest.json');om=load(prior/'manifest.json')
    require(m['reference']==om['reference']==PIN,'wrong upstream')
    known,whole,any_sites=ledger(directory,m);old_known,old_whole,old_any=ledger(prior,om)
    require((known,whole,any_sites)==(old_known,old_whole,old_any),'fixed cohort must not change source ledger')
    profiles={};selected={};mdsel={};mdhashes={};sites=set();counts=Counter()
    for profile in SITES:
        sel,h=select(profile,up);oldpath=prior/(profile+'.json');path=directory/(profile+'.json')
        previous=bind(profile,verified_receipt(oldpath,om),om,h)
        current=bind(profile,verified_receipt(path,m),m,h)
        for field in ('source_sha256','suite_sha256','original_test_sha256','inputs_sha256','harness_sha256','sources','transport_sha256','reference_worker_sha256'):
            require(previous.get(field)==current.get(field),'changed historical source/transport: '+profile+' '+field)
        if profile=='p25-receiver-repeat' and oldpath!=path:
            require(previous['driver_sha256']==digest((VER/'constructed25/replay.py').read_bytes()),'unrecognized prior receiver comparator')
            if receiver_repeat_prior is None:
                require(current['driver_sha256']==digest((VER/'local_receivers27/replay.py').read_bytes()),'unrecognized comparison-only wrapper transition')
                require(current['prior_receipt_sha256']==digest(oldpath.read_bytes()),'unbound prior fixed receiver comparison')
            else:
                middle=Path(receiver_repeat_prior)
                midpath=middle/'p25-receiver-repeat.json';midm=load(middle/'manifest.json')
                mid=bind(profile,verified_receipt(midpath,midm),midm,h)
                require(mid['driver_sha256']==digest((VER/'local_receivers27/replay.py').read_bytes()) and mid['prior_receipt_sha256']==digest(oldpath.read_bytes()),'unbound intervening P27 result')
                require(current['driver_sha256']==digest((VER/'luau_receiver28/replay.py').read_bytes()) and current['prior_receipt_sha256']==digest(midpath.read_bytes()),'unrecognized P28 comparison-only wrapper')
                require(previous['sources']==mid['sources']==current['sources'],'changed receiver underlying original transport')
        else:
            require(previous.get('driver_sha256')==current.get('driver_sha256'),'changed historical verifier')
        a=observe(previous,sel);b=observe(current,sel)
        # Exact source sites were already whole-body paired; all parameter identities are preserved.
        domain={k[:2]for k in sel};require(domain<=known and domain<=old_whole and not domain & sites,'new/duplicate fixed source site')
        sites|=domain
        if profile in ('scoped-file','p24-mcp'):mdsel.update(sel);mdhashes.update(h)
        selected.update(sel)
        rows=[];ct=Counter()
        for k,s in sel.items():
            ref=b[k]['reference'];nat=b[k]['rust'];previous=a[k]['rust']
            before=outcome(previous)=='passed';after=outcome(nat)=='passed'
            ct.update(original_asserted_pass=1,previous_raw_pass=int(before),current_raw_pass=int(after),gains=int(after and not before),losses=int(before and not after))
            rows.append(dict(**s,reference=ref,native=nat,prior_native=previous))
        counts.update(ct)
        profiles[profile]=dict(source_sha256=h,prior_sha256=digest(oldpath.read_bytes()),report_sha256=digest(path.read_bytes()),counts=dict(ct),cases=rows)
    require(len(sites)==60 and len(selected)==80 and sum(STATIC.values())==184,'wrong fixed domain')
    require(counts['previous_raw_pass']==46 and counts['original_asserted_pass']==80,'wrong historical fixed baseline')
    return dict(reference=PIN,product_commit=m['product_commit'],binary_sha256=m['binary_sha256'],prior_product_commit=om['product_commit'],prior_binary_sha256=om['binary_sha256'],prior_manifest_sha256=digest((prior/'manifest.json').read_bytes()),ledger_sha256=digest((directory/'phase26-inventory.json').read_bytes()),distinct_source_sites=60,static_expect_sites=184,runtime_rows=80,new_declaration_sites=0,counts=dict(counts),explicit_markdown=(markdown(directory,m,mdsel,mdhashes) if extra else None),profiles=profiles)
if __name__=='__main__':
    import argparse
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('upstream',type=Path);parser.add_argument('snapshot',type=Path);parser.add_argument('prior',type=Path);parser.add_argument('--out',type=Path,required=True);parser.add_argument('--receiver-repeat-prior',type=Path)
    arg=parser.parse_args();d=measure(arg.upstream.resolve(),arg.snapshot.resolve(),arg.prior.resolve(),receiver_repeat_prior=arg.receiver_repeat_prior);arg.out.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n')
    print(d['counts'],d['explicit_markdown'])
