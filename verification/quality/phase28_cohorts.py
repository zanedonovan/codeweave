"""Join exact P28 source identities: 20 first-any candidates, 45 fixed repeats."""
from collections import Counter
import json
from pathlib import Path
import subprocess

from phase14_cohorts import PIN, ROOT, VER, digest, load, require, sdict
from phase15_cohorts import verified_receipt
from phase17_cohorts import ident
from phase19_cohorts import outcome
from phase27_cohorts import ledger, select as receiver_select
from phase26_cohorts import select as provider_select

SITES={
 'store':{'git-hooks':[50,68,78,90,102,116,129]},
 'mcp':{'startup-handshake':[31,36,41,46,52,60,69,78,88,97,112],'mcp-startup-orphan':[86,98]},
 'rn':{'react-native-bridge':[82,90,97,106,113,132,149,168,185,204,225,244,256,272,281,313]},
}
AST='quality/phase16_sites.cjs'
STARTUP='quality/phase28_sites.cjs'
REF_ONLY={'startup-handshake.test.ts'}
NEW=frozenset((f+'.test.ts',l)for k in ('store','mcp')for f,ls in SITES[k].items()for l in ls)
SUPPORT={
 'store':['git_hooks28/run.py','git_hooks28/adapter.mjs','portable_bodies/run.py',AST],
 'mcp':['stdio_startup/original.py','stdio_startup/sites.cjs','cli_entrypoints/launcher.cjs','task_context/assertions.mjs','portable_bodies/run.py'],
}

def select(key,up):
    if key=='receiver':return receiver_select('p25-receiver-repeat',up)
    if key=='index':return provider_select('index',up)
    rows={};hashes={}
    for stem,lines in SITES[key].items():
        file=stem+'.test.ts';src=subprocess.check_output(['git','-C',up,'show',f'{PIN}:__tests__/{file}'])
        hashes[file]=digest(src)
        selector=STARTUP if key=='mcp' else AST
        doc=json.loads(subprocess.check_output(['node',VER/selector,up],input=json.dumps(dict(file=file,source=src.decode(),lines=lines)).encode()))
        require({r['line']for r in doc}==set(lines),'incorrect pinned source identities')
        for r in doc:
            k=ident(r);require(k not in rows and r['file']==file,'duplicate/foreign source identity')
            require(r['condition']==('posix' if file=='mcp-startup-orphan.test.ts' else None) and r['parameter_id'] is None,'unexpected runtime guard')
            rows[k]=r
    return rows,hashes

def ensure_runtime(c,base):
    require(c['expect_sites']==base['expect_sites'] and c.get('parameter_id')==base.get('parameter_id')
            and c.get('parameter_origin')==base.get('parameter_origin'),'changed pinned literal/parameter')
    # The unchanged startup runner omits its POSIX condition; the independent
    # pinned AST determines it. An explicit contradictory receipt is invalid.
    require('condition' not in c or c['condition']==base.get('condition'),'changed pinned runtime condition')
    require(not c.get('platform_skipped') and not c.get('not_attempted'),'unexecuted credit')

def typed_counts(key,rep,m,h,up):
    require(rep['upstream']==PIN and rep['binary_sha256']==m['binary_sha256'],'wrong active binary')
    if key=='store':
        require(rep['suites']==h,'wrong Git source')
        require(rep['sources']==sdict([VER/f for f in SUPPORT[key]],ROOT),'wrong Git runner/adapter')
    else:
        require(rep['source_sha256']=={p.removesuffix('.test.ts'):v for p,v in h.items()},'wrong MCP original source')
        require(rep['harness_sha256']==sdict([VER/f for f in SUPPORT[key]],VER),'wrong MCP harness')
        require(rep['package_sha256']==digest(subprocess.check_output(['git','-C',up,'show',f'{PIN}:package.json'])),'wrong pinned package')
    return rep

def observe_new(key,rep,sel):
    rows=[];seen=set();ct=Counter()
    for c in rep['cases']:
        k=ident(c);require(k in sel and k not in seen,'unexpected/duplicate runtime row');seen.add(k)
        base=sel[k];ensure_runtime(c,base)
        ref,nat=c['reference'],c['rust']
        def calls(x):return x['assertion_calls' if key=='store' else 'observed_assertion_calls']
        require(outcome(ref)=='passed' and type(calls(ref))is int and calls(ref)>0,'missing actual original assertions')
        require(key!='mcp' or ref.get('asserted') is True,'contradictory original assertion flag')
        ct['original_asserted_pass']+=1;ct['observed_original_assertion_calls']+=calls(ref)
        require((nat is None)==(key=='mcp' and c['file'] in REF_ONLY),'unsupported helper falsely paired')
        if nat is None:
            require(bool(c.get('native_scope')),'reference-only reason absent')
            ct['reference_only']+=1
        else:
            require(not c.get('native_scope'),'paired body has exclusion')
            require(type(calls(nat))is int and calls(nat)>0,'native body never reached matcher')
            require(key!='mcp' or nat.get('asserted') is True,'contradictory native assertion flag')
            ct['paired']+=1;ct['native_raw_pass']+=outcome(nat)=='passed';ct['observed_native_assertion_calls']+=calls(nat)
        rows.append(dict(**base,reference=ref,native=nat,native_exclusion=c.get('native_scope')))
    require(seen==sel.keys(),'incomplete original cohort')
    if key=='mcp':
        require(rep.get('counts')=={'reference':{'actual':ct['original_asserted_pass'],'passed':ct['original_asserted_pass']},'rust':{'actual':ct['paired'],'passed':ct['native_raw_pass']}},'contradictory MCP execution counts')
    return dict(ct),rows

def observe_repeat(rep,previous,sel):
    def map_rows(d):
        out={}
        for c in d['cases']:
            k=ident(c);require(k in sel and k not in out,'wrong repeat invocation')
            ensure_runtime(c,sel[k]);require(outcome(c['reference'])=='passed','repeat original nonpass')
            outcome(c['rust']);out[k]=c
        require(out.keys()==sel.keys(),'incomplete repeat source identities')
        return out
    a,b=map_rows(previous),map_rows(rep)
    ct=Counter();rows=[]
    for k,s in sel.items():
        old=a[k]['rust'];nat=b[k]['rust']
        before=outcome(old)=='passed';after=outcome(nat)=='passed'
        ct.update(original_asserted_pass=1,previous_raw_pass=int(before),current_raw_pass=int(after),gains=int(after and not before),losses=int(before and not after))
        rows.append(dict(**s,reference=b[k]['reference'],native=nat,prior_native=old))
    return dict(ct),rows

def measure(up,directory,prior):
    m=load(directory/'manifest.json');om=load(prior/'manifest.json')
    known,whole,paired=ledger(directory,m);old_known,old_whole,old_paired=ledger(prior,om)
    require((known,whole,paired)==(old_known,old_whole,old_paired),'earlier attribution changed before new join')
    before=len(whole),len(paired);profiles={};seen=set();new_counts=Counter();repeated_counts=Counter()
    for key in ('store','mcp'):
        name=f'p28-{key}.json';path=directory/name
        sel,h=select(key,up);rep=typed_counts(key,verified_receipt(path,m),m,h,up)
        ct,rows=observe_new(key,rep,sel)
        domain={k[:2]for k in sel}
        require(domain<=known and not domain & seen and not domain & old_paired and domain<=NEW,'wrong prior unlinked membership')
        seen|=domain
        for r in rows:
            if r['native'] is not None:k=r['file'],r['line'];whole.add(k);paired.add(k)
        new_counts.update(ct)
        profiles[key]=dict(source_sha256=h,report_sha256=digest(path.read_bytes()),counts=ct,cases=rows)
    for key,name,oldname in [('index','p28-kmp-repeat','p26-index'),('receiver','p25-receiver-repeat','p25-receiver-repeat'),('rn','p28-rn-repeat',None)]:
        path=directory/(name+'.json');rep=verified_receipt(path,m);sel,h=select(key,up)
        if key=='rn':
            require(rep['upstream']==PIN and rep['cli_sha256']==m['binary_sha256'] and rep['prior_cli_sha256']==om['binary_sha256']
                    and rep['source_sha256']==h['react-native-bridge.test.ts'] and rep['new_declaration_sites']==0,'wrong RN repeat subject')
            require(rep['driver_sha256']==digest((VER/'kotlin_rn28/replay.py').read_bytes()),'wrong RN comparison driver')
            old=[];actual=[]
            for raw,helper in [('p20-mobile','mobile_probe_sha256'),('p22-framework','route_probe_sha256')]:
                a=prior/(raw+'.json');b=directory/(raw+'.json')
                x=verified_receipt(a,om);y=verified_receipt(b,m)
                require(rep['reports'][raw]==dict(prior_sha256=digest(a.read_bytes()),current_sha256=digest(b.read_bytes()),sdk_sha256=y['sdk_sha256'],prior_sdk_sha256=x['sdk_sha256']),'wrong RN exact raw receipt')
                require(y['cli_sha256']==m['binary_sha256'] and y['sdk_sha256']==m[helper] and x['cli_sha256']==om['binary_sha256'] and x['sdk_sha256']==om[helper] and x['transport_sha256']==y['transport_sha256'],'wrong actual RN executable/harness')
                require(x['source_sha256']==y['source_sha256'] and y['source_sha256']['react-native-bridge.test.ts']==h['react-native-bridge.test.ts'],'wrong pinned RN source')
                old.extend(c for c in x['cases'] if c['file']=='react-native-bridge.test.ts')
                actual.extend(c for c in y['cases'] if c['file']=='react-native-bridge.test.ts')
            require([{k:v for k,v in c.items() if k not in ('prior_rust','historical_profile')}for c in rep['cases']]==actual,'RN raw status modified by comparator')
            previous={'cases':old}
        else:
            a=prior/(oldname+'.json');previous=verified_receipt(a,om)
            require(rep['upstream']==PIN and rep['new_declaration_sites']==0,'wrong repeat subject')
            if key=='index':
                require(rep['probe_sha256']=={'cli':m['binary_sha256'],'source':m['extraction_probe_sha256'],'graph':m['graph_probe_sha256']},'wrong KMP repeat transports')
                require(rep['source_sha256']==h['extraction.test.ts'] and rep['accepted_previous_receipt_sha256']==digest(a.read_bytes()),'wrong prior KMP source')
                require(rep['comparison_driver_sha256']==digest((VER/'kmp_typealias28/replay.py').read_bytes()) and rep['historical_body_driver_sha256']==digest((VER/'providers26/replay.py').read_bytes()),'wrong KMP wrapper')
                require(rep['harness_sha256']==previous['harness_sha256'],'changed KMP source transport')
            else:
                require(rep['binary_sha256']==m['binary_sha256'] and rep['source_sha256']==previous['source_sha256'] and rep['sources']==previous['sources'],'wrong receiver source/binary/transport')
                require(rep['driver_sha256']==digest((VER/'luau_receiver28/replay.py').read_bytes()) and rep['prior_receipt_sha256']==digest(a.read_bytes()),'wrong receiver comparator')
        ct,rows=observe_repeat(rep,previous,sel)
        domain={k[:2]for k in sel};require(domain<=old_whole and domain<=known and not domain & seen,'repeated identity not previously paired')
        seen|=domain;repeated_counts.update(ct)
        profiles[key]=dict(source_sha256=h,report_sha256=digest(path.read_bytes()),counts=ct,cases=rows)
    static=sum(sum({(r['file'],r['line']):r['expect_sites']for r in p['cases']}.values())for p in profiles.values())
    require(len(seen)==65 and len(seen & NEW)==20 and len(seen-NEW)==45 and static==155,'wrong fixed P28 source domain')
    require(sum(len(p['cases'])for p in profiles.values())==85,'wrong total expanded runtime rows')
    require(new_counts['original_asserted_pass']==20 and new_counts['paired']==9 and new_counts['reference_only']==11 and repeated_counts['original_asserted_pass']==65,'wrong invocation attribution')
    require(repeated_counts['previous_raw_pass']==48,'wrong prior raw fixed baseline')
    return dict(reference=PIN,product_commit=m['product_commit'],binary_sha256=m['binary_sha256'],
                prior_ledger_sha256=digest((directory/'phase26-inventory.json').read_bytes()),
                recognized_census=len(known),whole_before=before[0],whole_after=len(whole),any_before=before[1],any_after=len(paired),unlinked=len(known)-len(paired),
                distinct_source_sites=len(seen),static_expect_sites=static,planned_runtime_rows=85,
                new_distinct_source_sites=20,new_static_expect_sites=44,repeat_distinct_source_sites=45,repeat_static_expect_sites=111,
                new_runtime_counts=dict(new_counts),repeated_runtime_counts=dict(repeated_counts),profiles=profiles,
                scope='Seven genuine original temporary Git hook process bodies and two genuine original local stdio process bodies are new pairs; eleven JS helper bodies are original-only. Other 45 source declarations and 65 literal/parameter rows were already attributable; no new credit. Authored Kotlin provider, R/Luau compiler and local lifecycle controls remain separate.')

if __name__=='__main__':
    import argparse
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('snapshot',type=Path);p.add_argument('prior',type=Path);p.add_argument('--out',required=True,type=Path)
    a=p.parse_args();d=measure(a.upstream.resolve(),a.snapshot.resolve(),a.prior.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n')
    print(d['new_runtime_counts'], d['repeated_runtime_counts'])
