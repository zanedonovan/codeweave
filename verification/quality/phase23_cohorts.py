"""Reconstruct selected declarations and restrained literal expansions from the pinned Vitest sources."""
from collections import Counter
import json
import subprocess
from phase14_cohorts import PIN, ROOT, VER, digest, load, require, sdict
from phase15_cohorts import verified_receipt
from phase17_cohorts import ident
from phase18_cohorts import previous_sites
from phase19_cohorts import outcome
SITES={'extract': {'extraction': [2768, 2800, 2832, 2846, 4353, 4363, 4372, 4382, 4399, 4474, 4483, 5497, 5543, 5666, 6262, 9977],
             'resolution': [94],
             'pr19-improvements': [98, 103, 108, 112]},
 'index': {'extraction': [6005,
                          6045,
                          6060,
                          6088,
                          6155,
                          6882,
                          6898,
                          6914,
                          6932,
                          6946,
                          6970,
                          7038,
                          7064,
                          7094,
                          7113,
                          7142,
                          7166,
                          7197,
                          7234,
                          7258,
                          7279,
                          7296]},
 'store': {'security': [53, 65, 77, 89, 101, 113, 125, 137, 216, 220, 224, 228, 233, 238, 247, 252, 257, 263, 282, 545, 570, 599]},
 'mcp': {'cli-repo-flag': [81, 96],
         'cli-version': [44, 49, 53, 59, 66],
         'cli-no-color': [86, 93, 98, 103, 111, 117],
         'mcp-initialize': [126, 138, 166],
         'mcp-roots': [104, 136, 161]},
 'framework': {'celery-dispatch-synthesizer': [32, 114],
               'laravel-event-synthesizer': [38, 161],
               'mediatr-dispatch-synthesizer': [38, 119],
               'spring-event-synthesizer': [39, 121],
               'sidekiq-dispatch-synthesizer': [37, 120],
               'erlang-behaviour-synthesizer': [49, 126, 160],
               'closure-collection-synthesizer': [42, 135],
               'object-registry-synthesizer': [31],
               'nix-option-synthesizer': [49, 85, 127, 155, 195, 241],
               'synthesis-tail-scaling': [33]}}
EXPECT={'extract':64,'index':62,'store':38,'framework':80,'mcp':41}
PARAMETERS={('cli-repo-flag.test.ts',81):7,('cli-repo-flag.test.ts',96):7,('cli-version.test.ts',44):5}
def select(key,up):
    rows,hashes={},{}
    sites={}
    for stem,lines in SITES[key].items():
        file=stem+'.test.ts'; src=subprocess.check_output(['git','-C',up,'show',f'{PIN}:__tests__/{file}'])
        hashes[file]=digest(src)
        for parameterized,selector in [(True,'phase23_parameters.cjs'),(False,'phase16_sites.cjs')]:
            wanted=[l for l in lines if ((file,l) in PARAMETERS)==parameterized]
            if not wanted:continue
            io=json.dumps({'file':file,'lines':wanted,'source':src.decode()}).encode()
            parsed=json.loads(subprocess.check_output(['node',VER/'quality'/selector,up],input=io))
            require(Counter(c['line'] for c in parsed)==Counter({l:PARAMETERS.get((file,l),1) for l in wanted}),'wrong source/parameter domain')
            for c in parsed:
                site=file,c['line'];wanted_condition=None
                require(c['file']==file and c['expect_sites']>0 and c['condition']==wanted_condition and (c['parameter_origin'] is not None)==parameterized and ident(c) not in rows,'ambiguous or inapplicable source')
                rows[ident(c)]=c;sites[site]=c['expect_sites']
    require(sum(sites.values())==EXPECT[key],'incorrect pinned static expectation count')
    return rows,hashes

WEAK={('extraction.test.ts',n) for n in (2768,2800,2832,2846,4353,4363,4372,4382,4399,6262)} | {(stem+'.test.ts',n) for stem,ls in SITES['framework'].items() if stem!='synthesis-tail-scaling' for n in ls}
LANE='portable_bodies/run.py'
AST='quality/phase16_sites.cjs'
SUPPORT={
 'mcp':['cli_entrypoints/'+s for s in ('original.py','launcher.cjs','graph.mjs','literals.cjs')]+['quality/phase23_parameters.cjs','task_context/assertions.mjs',LANE],
 'index':['razor_tree23/'+s for s in ('run.py','adapter.mjs')]+['extended_bodies/select.cjs',LANE,'sync_workspace/adapter.mjs','resolution_bodies/adapter.mjs','php_members21/adapter.mjs'],
 'extract':['language_bindings23/'+s for s in ('run.py','adapter.mjs')]+[AST,LANE,'extraction_bodies/run_extraction.py','member_ownership/adapter.mjs','native_dialects/adapter.mjs','extraction_bodies/adapter.mjs','c_family_rules/adapter.mjs','graph_bodies/adapter.mjs','extended_bodies/graph-adapter.mjs','portable_bodies/adapter.mjs','resolution_bodies/adapter.mjs'],
 'store':['file_boundaries/run.py','file_boundaries/adapter.mjs',LANE,AST,'portable_bodies/adapter.mjs','watch_storage/adapter.mjs','local_corpus/adapter.mjs','watch_storage/supervise.py'],
 'framework':['framework23/run.py','framework23/adapter.mjs',LANE,AST,'portable_bodies/adapter.mjs'],
}
def bind(key,report,m,sources,up):
    require(report['upstream']==PIN,'wrong upstream')
    fields={'mcp':{'binary_sha256':'binary_sha256'},'index':{'binary_sha256':'binary_sha256'},
            'store':{'binary_sha256':'binary_sha256','probe_sha256':'file_boundary_probe_sha256'},
            'framework':{'cli_sha256':'binary_sha256'},
            'extract':{'cli':'binary_sha256','source':'c_family_probe_sha256','graph':'graph_probe_sha256'}}[key]
    provided=report['probe_sha256'] if key=='extract' else report
    for field,name in fields.items():
        h=m[name];require(isinstance(h,str) and len(h)==64 and all(t in '0123456789abcdef' for t in h) and provided[field]==h,'wrong native binary: '+name)
    short={k.removesuffix('.test.ts'):v for k,v in sources.items()}
    attr,expected={'mcp':('suite_sha256',short),'index':('original_sha256',sources.get('extraction.test.ts')),'store':('suites',sources),'framework':('source_sha256',sources),'extract':('suite_sha256',short)}[key]
    require(report[attr]==expected,'pinned test source differs')
    if key=='mcp':
        data=subprocess.check_output(['git','-C',up,'show',PIN+':package.json'])
        require(report['expected_package_sha256']==digest(data) and report['expected_original_package_version']==json.loads(data)['version'],'different original CLI version oracle')
    paths=[VER/f for f in SUPPORT[key]]
    if key=='extract':paths.extend(ROOT/f for f in ['crates/extract/examples/c_family_probe.rs','crates/core/examples/graph_query_probe.rs'])
    if key=='store':paths.append(ROOT/'crates/cli/examples/file_boundary_probe.rs')
    attr={'mcp':'harness_sha256','index':'harness_sha256','store':'sources','framework':'transport_sha256','extract':'harness_sha256'}[key]
    require(report[attr]==sdict(paths,VER if key=='mcp' else ROOT),'verification support identity differs')
def check_conditional(report):
    """The literal loop's result without a guard is evidence, not automatically a pass."""
    case,=[c for c in report['cases'] if (c['file'],c['line'])==('security.test.ts',263)]
    raw=report['line_263_unguarded']
    require(set(raw)=={'reference','rust'},'missing literal conditional observation')
    for lane in ('reference','rust'):
        direct,guarded=raw[lane],case[lane]
        n=direct['assertion_calls']
        require(type(n)is int and n>=0 and n==guarded['assertion_calls'],'inconsistent conditional reach')
        outcome(direct);outcome(guarded)
        if n==0 and direct['status']=='passed':
            require(guarded['status']=='failed' and guarded['failure']=='Error: expected any number of assertion, but got none','unguarded empty loop credited or misclassified')
        else:
            require(direct['status']==guarded['status'],'changed guarded result for executed conditional')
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
        if key=='store':
            for w in [ref,nat]:
                calls=w['assertion_calls'];require(type(calls)is int and calls>=0 and (w['status']!='passed' or calls>0),'unasserted Store success')
        counts['paired']+=1;counts['native_raw_pass']+=nat['status']=='passed'
        counts['original_asserted_pass']+=ref['status']=='passed'
        rows.append(row)
    require(seen==selected.keys(),'incomplete original cohort')
    return dict(counts),rows

def measure(up,directory):
    m=load(directory/'manifest.json')
    known,whole,paired=previous_sites(directory,m)
    for n in range(18,23):
        old=load(directory/f'phase{n}-inventory.json')
        require((old['product_commit'],old['binary_sha256'],old['reference'],old['prior_ledger_sha256'])==(m['product_commit'],m['binary_sha256'],PIN,digest((directory/f'phase{n-1}-inventory.json').read_bytes())),'wrong prior inventory')
        for profile in old['profiles'].values():
            for r in profile['cases']:
                if r['native'] is not None:k=r['file'],r['line'];whole.add(k);paired.add(k)
        require((len(known),len(whole),len(paired))==(old['recognized_census'],old['whole_after'],old['any_after']),'wrong prior denominator')
    before=len(whole),len(paired);old_weak=paired-whole
    seen=set();counts=Counter();profiles={}
    for key in SITES:
        path=directory/f'p23-{key}.json';rep=verified_receipt(path,m);sel,h=select(key,up);bind(key,rep,m,h,up)
        if key=='store': check_conditional(rep)
        ct,rows=observe(key,rep['cases'],sel);new={(x['file'],x['line']) for x in rows}
        require(new<=known and not new & (whole|seen),'overlapping or unknown source case')
        seen|=new
        executed={(x['file'],x['line'])for x in rows if x['native'] is not None}
        whole|=executed;paired|=executed;counts.update(ct)
        profiles[key]=dict(source_sha256=h,report_sha256=digest(path.read_bytes()),counts=ct,cases=rows)
    require(len(seen)==107 and seen&old_weak==set(WEAK) and sum(len(g['cases'])for g in profiles.values())==123,'unexpected prior evidence or selected rows')
    return dict(reference=PIN,product_commit=m['product_commit'],binary_sha256=m['binary_sha256'],
                prior_ledger_sha256=digest((directory/'phase22-inventory.json').read_bytes()),recognized_census=len(known),
                whole_before=before[0],whole_after=len(whole),any_before=before[1],any_after=len(paired),unlinked=len(known)-len(paired),
                distinct_source_sites=len(seen),static_expect_sites=sum(EXPECT.values()),runtime_rows=123,new_runtime_counts=dict(counts),profiles=profiles,
                scope='107 selected source declarations, 32 with previous weaker evidence. Two seven-command loops and one five-spelling loop account for the difference between source sites and runtime invocations. 285 source expect sites are not a measured runtime assertion count; empty conditional bodies cannot earn a positive result.')

if __name__=='__main__':
    import argparse
    from pathlib import Path
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('snapshot',type=Path);p.add_argument('--out',type=Path,required=True)
    arg=p.parse_args();d=measure(arg.upstream.resolve(),arg.snapshot.resolve());arg.out.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n')
