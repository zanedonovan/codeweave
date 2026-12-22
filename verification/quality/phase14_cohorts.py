"""Cross-check four new raw profiles against pinned source and the prior whole-body ledger."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import subprocess
from behavior_inventory import PIN

VER = Path(__file__).resolve().parents[1]
ROOT = VER.parent
GROUP_SELECTOR = 'extended_bodies/select.cjs'
SITE_SELECTOR = 'file_views/sites.cjs'
LANE = 'portable_bodies/run.py'
C_GROUPS = ['Import Extraction ' + n for n in [
    'C/C++ return type capture (#645)', 'C++ macro-prefixed class/struct misparse (#946 → recovered in #1061)',
    'C++ export-macro class recovery (#1061)', 'C++ in-body reflection-macro annotations do not collapse the class (UE)',
    'C++ member/method-level export macros do not orphan declarations (UE)', 'C++ mid-line UE annotation macros do not collapse the enum/class (UE)',
    'C++ dense Unreal-Engine header regression (#1160/#1158)', 'C++ universal macro-mangled name recovery',
    'C++ templated base-class inheritance (#1043)', 'C leading attribute macro before typedef return type (#1211)',
    'C++ stack-allocation construction (#1035)']] + ['C/C++ kernel-port preParse blanks (R7a)']
WATCH_GROUPS = ['FileWatcher debounced sync','FileWatcher pending file tracking (#403)','FileWatcher callbacks']
GO_LINES = {933,940,946,954,968,978,989,999,1016,1025,1034,1042,1052,1717}
SOURCE = {'c-rules':'extraction','pending':'watcher','go':'frameworks','refresh':'installer-targets'}
COUNT = {'c-rules':46, 'pending':8, 'go':14, 'refresh':17}

def require(ok, msg):
    if not ok: raise ValueError(msg)
def digest(b):return hashlib.sha256(b).hexdigest()
def load(p):return json.loads(p.read_bytes())
def sdict(paths,relative):
    return {str(p.relative_to(relative)):digest(p.read_bytes()) for p in paths}

def select(key, upstream):
    file=SOURCE[key]+'.test.ts'
    raw=subprocess.check_output(['git','-C',upstream,'show',f'{PIN}:__tests__/{file}'])
    if key=='refresh':
        cmd='quality/parameter_titles.cjs';data=raw
    elif key=='go':
        cmd=SITE_SELECTOR;data=json.dumps({file:raw.decode()}).encode()
    else:
        cmd=GROUP_SELECTOR;groups=C_GROUPS if key=='c-rules' else WATCH_GROUPS
        data=json.dumps({file:{'source':raw.decode(),'groups':groups}}).encode()
    matches=json.loads(subprocess.check_output(['node',VER/cmd,upstream],input=data))
    if key=='go':
        matches=[r for r in matches if r['line'] in GO_LINES]
        require(sum(x['expect_sites'] for x in matches)==23,'wrong Go source expect sites')
    if key=='refresh':
        require(Counter(x['line'] for x in matches)==Counter([1295,1305,1312,1320,1347,1363,1370,1385,1414,1439,1439,1463,1463,1581,1634,1644,1660]),'wrong parameter cardinality')
    by_id={(r['line'],r['title']):r for r in matches}
    require(len(by_id)==len(matches)==COUNT[key] and all(x['file']==file and x['expect_sites']>0 for x in matches),'missing, repeated or empty source selector: '+key)
    return by_id,digest(raw)

def observations(key, report, selected):
    seen=set();rows=[];counts=Counter()
    for c in report['cases']:
        ident=c.get('line'),c.get('title')
        require(ident in selected and ident not in seen,'unexpected or duplicate original identity')
        s=selected[ident];seen.add(ident)
        if key!='refresh':
            require((c.get('file'),c.get('expect_sites'))==(s['file'],s['expect_sites']),'wrong pinned suite or source expect count')
        ref=c.get('reference'); nat=c.get('native' if key=='refresh' else 'rust')
        require(isinstance(ref,dict) and ref.get('status')=='passed','not a completed source run')
        if s.get('reference_only'):
            require('native' in c and nat is None,'reference-only workflow presented as measured native')
            counts['reference_only']+=1
        else:
            require(isinstance(nat,dict) and nat.get('status') in ('passed','failed'),'missing native outcome')
            if nat['status']=='failed':
                require(isinstance(nat.get('failure'),str) and nat['failure'].strip(),'no native failure provenance')
            counts['paired']+=1; counts['native_raw_pass']+=nat['status']=='passed'
        rows.append(dict(**s,reference=ref,native=nat))
    require(seen==selected.keys(),'incomplete original selection')
    return dict(counts),rows

def bind(key, r, m, source_hash):
    require(r['upstream']==PIN,'wrong upstream')
    src='original_sha256' if key=='go' else 'source_sha256'
    require(r.get(src)==source_hash,'input blob mismatch')
    ids={
        'pending':{'probe_sha256':'watch_queue_probe_sha256'},'go':{'sdk_sha256':'route_probe_sha256'},
        'c-rules':{'probe_sha256':'c_family_probe_sha256'},
        'refresh':{'cli_sha256':'binary_sha256','helper_sha256':'managed_toml_probe_sha256'}}[key]
    for field,key_name in ids.items():
        h=m.get(key_name)
        require(isinstance(h,str) and len(h)==64 and all(c in '0123456789abcdef' for c in h) and r.get(field)==h,'incorrect product/probe digest: '+key_name)
    if key=='c-rules':require(r.get('baseline') is False,'baseline helper is not a native normalization observation')
    return ids

def past_sets(directory, m):
    old=load(directory/'vitest-inventory.json'); prior=load(directory/'phase13-inventory.json')
    require(prior['binary_sha256']==old['binary_sha256']==m['binary_sha256'] and
            prior['product_commit']==old['product_commit']==m['product_commit'] and prior['reference']==old['reference']==PIN and
            prior['baseline_sha256']==digest((directory/'vitest-inventory.json').read_bytes()),'unbound prior and current artifact')
    whole=set(); anypaired=set();known=set()
    for f,group in old['files'].items():
        for r in group['cases']:
            k=f.removeprefix('__tests__/'),r['line']; known.add(k); ev=r.get('evidence',{})
            if any(name.startswith('unchanged_') for name in ev):whole.add(k)
            if set(ev)-{'reference_tests_run'}:anypaired.add(k)
    for cases in prior['cases'].values():
        for r in cases:
            k=r['file'],r['line'];known.add(k)
            if r['native'] is not None:whole.add(k);anypaired.add(k)
    require((len(known),len(whole),len(anypaired))==(prior['recognized_census'],prior['sites_whole_after'],prior['sites_any_after']),'inconsistent base declaration ledger')
    return known,whole,anypaired

def verify_harness(key, r):
    verpaths={
        'pending':[LANE,'watch_storage/adapter.mjs','portable_bodies/adapter.mjs','watch_storage/supervise.py','watch_storage/sites.cjs','watch_pending/adapter.mjs','watch_pending/run.py'],
        'c-rules':[LANE,GROUP_SELECTOR,'c_family_rules/run.py','extraction_bodies/run_extraction.py','c_family_rules/adapter.mjs','extraction_bodies/adapter.mjs'],
        'go':[LANE,SITE_SELECTOR,'framework_route_bodies/run.py','framework_route_bodies/go.py','framework_route_bodies/adapter.mjs'],
        'refresh':[LANE,'refresh_client/original.py','refresh_client/adapter.mjs'],
    }
    modules={'pending':['crates/cli/src/watch_queue.rs','crates/cli/examples/watch_queue_probe.rs'],'c-rules':['crates/extract/examples/c_family_probe.rs']}
    paths=[VER/p for p in verpaths[key]]+[ROOT/p for p in modules.get(key,[])]
    support='sources' if key in ('pending','go') else 'harness_sha256'
    relative=VER if key=='refresh' else ROOT
    require(r.get(support)==sdict(paths,relative),'incorrect native adapter/selector/runner or source identity: '+key)

def measure(up, directory):
    m=load(directory/'manifest.json')
    known,whole,paired=past_sets(directory,m)
    before=(len(whole),len(paired)); outputs={};totals=Counter()
    for profile in SOURCE:
        d=load(directory/('p14-'+profile+'.json'))
        selected,sh=select(profile,up)
        bind(profile,d,m,sh); verify_harness(profile,d)
        counts,rows=observations(profile,d,selected)
        totals.update(counts)
        for r in rows:
            k=r['file'],r['line'];require(k in known,'new declaration is outside the recognized pinned universe')
            if r['native'] is not None:
                whole.add(k);paired.add(k)
        outputs[profile]=dict(source_sha256=sh,report_sha256=digest((directory/('p14-'+profile+'.json')).read_bytes()),counts=counts,cases=rows)
    return dict(reference=PIN,product_commit=m['product_commit'],binary_sha256=m['binary_sha256'],prior_ledger_sha256=digest((directory/'phase13-inventory.json').read_bytes()),recognized_census=len(known),whole_before=before[0],whole_after=len(whole),any_before=before[1],any_after=len(paired),unlinked=len(known)-len(paired),new_runtime_counts=dict(totals),profiles=outputs,scope='Four finite pinned groups. Parameterized invocations do not add source declarations. Source-only all-agent workflows do not add native coverage. Checked helpers are not full project execution.')
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('snapshot',type=Path);p.add_argument('--out',type=Path,required=True)
    a=p.parse_args();d=measure(a.upstream.resolve(),a.snapshot.resolve());a.out.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n');print({k:v for k,v in d.items() if k not in ('profiles','scope')})
