"""Attach complete, pinned Phase 11 body observations. No semantic-control to raw-pass promotion."""
from collections import Counter
import hashlib
import json
from pathlib import Path
import subprocess

V = Path(__file__).resolve().parents[1]
PIN = '0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
L, X, A = 'portable_bodies/run.py', 'extended_bodies/select.cjs', 'portable_bodies/adapter.mjs'
S, W = 'watch_storage/supervise.py', 'watch_storage/adapter.mjs'
# Named groups are inclusion criteria, not case count proxies.
GROUPS = {
 'dispatch_graph': {'c-fnptr-synthesizer':['c-fnptr dispatch synthesizer']},
 'dispatch_extract': {'extraction':['Import Extraction '+t for t in ('TypeScript/JavaScript imports','Java imports','C++ out-of-line template method receivers (#1286)')]},
 'wal': {'wal-deferral':['DatabaseConnection WAL helpers','checkpointWalTruncate (§7a.1 file containment)'],'wal-heal':['WAL heal after killed sessions (#1431)']},
 'edge': {'db-perf':['edge identity uniqueness (#1034)']},
 'sync': {'sync':['Sync Module Sync resolves refs satisfied by a new export in another file (#1240)','Sync Module Sync rebinds or parks refs when a resolved symbol is removed (#1240 removal case)','Scoped sync parity (#watcher-scoped)']},
 'file': {'node-file-view':[],'symbol-lookup':[]},
 'config': {'config-secret-redaction':['config secret redaction (#383)'],'mcp-stale-slice':['MCP stale-slice guard (#1474)'],'source-provider':['SourceProvider resolution matrix']},
}
RECEIPTS = {
 'dispatch_graph':('scoped-dispatch','graph',15,'binary_sha256','binary_sha256'),
 'dispatch_extract':('scoped-dispatch','extract',16,'binary_sha256','extraction_probe_sha256'),
 'wal':('scoped-wal',None,9,'probe_sha256','wal_probe_sha256'),
 'edge':('scoped-edge',None,6,'probe_sha256','edge_probe_sha256'),
 'sync':('scoped-sync',None,12,'binary_sha256','binary_sha256'),
 'file':('scoped-file',None,20,'binary_sha256','binary_sha256'),
 'config':('scoped-config',None,22,'binary_sha256','binary_sha256'),
}
SUPPORT = {
 'dispatch_graph':('harness_sha256',[L,X,A,'native_dispatch_bodies/run.py','native_dispatch_bodies/graph-adapter.mjs']),
 'dispatch_extract':('harness_sha256',[L,X,'native_dispatch_bodies/run.py','extended_bodies/extract-adapter.mjs','extraction_bodies/adapter.mjs']),
 'wal':('support_sha256',[L,X,A,S,W,'wal_bodies/run.py','wal_bodies/adapter.mjs']),
 'edge':('support_sha256',[L,X,A,S,W,'edge_identity/run.py','edge_identity/adapter.mjs']),
 'sync':('transport_sha256',[L,X,'sync_remaining/run.py','sync_remaining/adapter.mjs']),
 'file':('source_sha256',[L,'file_views/original_bodies.py','file_views/bridge.py','file_views/sites.cjs','file_views/adapter.mjs','query_explore/explore_public.py']),
 'config':(None,[L,'config_navigation/adapter.mjs','config_navigation/original.py']),
}
SOURCE = {'dispatch_graph':'pinned_sources','dispatch_extract':'pinned_sources','wal':'inputs_sha256','edge':'source_sha256','sync':'inputs_sha256','file':'original_test_sha256','config':'source_sha256'}
def require(value, message):
    if not value: raise ValueError(message)
def digest(b):return hashlib.sha256(b).hexdigest()
def selection(up,k):
    src={n:subprocess.check_output(['git','-C',up,'show',f'{PIN}:__tests__/{n}.test.ts']) for n in GROUPS[k]}
    if k=='file':
        payload={n+'.test.ts':b.decode() for n,b in src.items()}; script=V/'file_views/sites.cjs'
    else:
        payload={n+'.test.ts':{'source':b.decode(),'groups':GROUPS[k][n]} for n,b in src.items()};script=V/X
    rows=json.loads(subprocess.check_output(['node',script,up],input=json.dumps(payload).encode()))
    sel={(x['file'],x['title']):x for x in rows}
    require(len(sel)==len(rows)==RECEIPTS[k][2],f'wrong original selection: {k}')
    return sel,{n:digest(b) for n,b in src.items()}
def attach(k,data,selected,files,marker):
    seen=set();count=Counter()
    for c in data['cases']:
        key=(c['file'],c['title']);require(key in selected and key not in seen,'missing or duplicate declaration')
        x=selected[key];seen.add(key)
        if k!='config':
            require((c['line'],c['expect_sites'])==(x['line'],x['expect_sites']),'statement identity or assertions changed')
        lookup=[s for s in files['__tests__/'+x['file']]['cases'] if s['line']==x['line']]
        require(len(lookup)==1 and (x['title']==lookup[0]['title'] or x['title'].endswith(' '+lookup[0]['title'])),'declaration identity not in baseline inventory')
        r=c['reference'];p=c['rust']
        require(r.get('status')=='passed','reference body did not complete successfully')
        if k=='config' and x['file']=='source-provider.test.ts':
            require(p is None,'reference-only provider fabricated')
            count['reference_only']+=1
            continue
        require(isinstance(p,dict) and p.get('status') in ('passed','failed'),'no comparable native result')
        if p['status']=='failed':require(bool(p.get('failure')),'unexplained native failure')
        ev=lookup[0].setdefault('evidence',{});require(marker not in ev,'same profile repeated')
        ev[marker]={'reference':r,'port':p}
        count['paired']+=1;count[p['status']]+=1
    require(seen==set(selected),'incomplete comparison')
    if 'total' in data:
        require((data['total'],data['reference_passed'],data['native_passed'])==(len(selected),len(selected),count['passed']),'incorrect stated totals')
    elif 'native_passed' in data:
        require(data['reference_passed']==len(selected) and data['native_passed']==count['passed'],'incorrect dispatch result total')
    return count
def bind_subject(k, data, manifest):
    _,_,_,field,manifest_field=RECEIPTS[k]
    require(isinstance(data.get(field),str) and data[field]==manifest.get(manifest_field) and len(data[field])==64,'wrong native artifact: '+k)

def join(reports,files,up,manifest):
    paths=[];counts={}
    for k,(receipt,sub,n,field,manifest_field) in RECEIPTS.items():
        p=reports/(receipt+'.json')
        if not p.exists():continue
        blob=json.loads(p.read_bytes());require(blob.get('upstream')==PIN,'wrong upstream')
        data=blob[sub] if sub else blob
        bind_subject(k,data,manifest)
        if k=='dispatch_graph':
            require(data.get('observer_sha256')==manifest['dispatch_probe_sha256'] and len(manifest['dispatch_probe_sha256'])==64,'wrong observer artifact')
        elif k=='dispatch_extract':require(data.get('observer_sha256') is None,'unexpected second observer')
        selected, h=selection(up,k)
        require(data[SOURCE[k]]==(h['db-perf'] if k=='edge' else h),'wrong original source')
        if k in ('sync','wal','edge'):require(data['describes']==GROUPS[k],'unexpected selected group')
        if k=='sync':
            payload=json.dumps([selected[pk] for pk in sorted(selected)],sort_keys=True,separators=(',',':')).encode()
            require(data['manifest_sha256']==digest(payload),'sync selection checksum changed')
        fname,names=SUPPORT[k];hs={name:digest((V/name).read_bytes()) for name in names}
        if k=='config':
            require((data['runner_sha256'],data['adapter_sha256'],data['lane_sha256'])==(hs[names[2]],hs[names[1]],hs[L]),'config runner changed')
        else:
            if k=='file':hs={'verification/'+name:v for name,v in hs.items()}
            require(data[fname]==hs,'transport changed: '+k)
        marker='unchanged_scoped_'+k;counts[marker]=attach(k,data,selected,files,marker);paths.extend((V/name for name in names));paths.append(p)
    return counts,paths
