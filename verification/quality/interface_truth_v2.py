"""Pure interface-only audit for the richer actual v2 observation schema.
No raw or overall verdict is produced by audit_interface_observation.
"""
from hashlib import sha256
import json
import re
from source_truth_v2 import (same, same_inventory, require_subject, interface_plan,
    INTERFACE_SUITE_SHA, INTERFACE_METADATA, key, need)
from observe_source_truth_v2 import projected_walk, REPO

def digest(value):
    return sha256(key(value).encode()).hexdigest()

def select_id(nodes, identity):
    matches = [n['id'] for n in nodes if key(n['natural']) == key(identity)]
    need(len(matches)==1, 'nonunique natural endpoint')
    return matches[0]

def audit_interface_observation(observation, binary_sha, graph_sha):
    require_subject(observation,binary_sha,graph_sha,INTERFACE_SUITE_SHA)
    plan=interface_plan(); pair=plan['omissions'][0]['pair']
    snapshots=observation['snapshots']
    same(list(snapshots),['literal','no-implements','restored'],'interface variant inventory')
    previous=None
    for name,snapshot in snapshots.items():
        negative=name=='no-implements'
        hashes=plan['variants'][int(negative)]['inputs']
        same(snapshot['inputs'],hashes,'input inventory')
        same(snapshot['published_inputs'],hashes,'published inventory')
        rev=snapshot['revision']
        need(isinstance(rev,str) and re.fullmatch(r'cg1-ast:[a-f0-9]{64}',rev), 'revision shape')
        same(snapshot['qualification_revision'],rev,'qualification revision')
        audit=snapshot['audit']; tables=audit['tables']; nodes=snapshot['nodes']
        need(set(tables)=={'file','node','edge','ref','raw_cache','virtual_site','direct_call_site','qualified_call_publication'},'audit table inventory')
        need(all(row[0]==REPO for rows in tables.values() for row in rows),'foreign persisted row')
        same(tables['qualified_call_publication'],[[REPO,rev]],'qualification publication')
        same(nodes,[{'id':r[1],'natural':r[2:7]} for r in tables['node']],'node inventory')
        need(len({n['id'] for n in nodes})==len(nodes),'duplicate node id')
        byid={n['id']:n['natural'] for n in nodes}
        same(snapshot['compiler_nodes'],[r for r in tables['node'] if r[7] is not None],'compiler node projection')
        same(snapshot['compiler_refs'],[r for r in tables['ref'] if r[5] is not None],'compiler ref projection')
        same(snapshot['compiler_nodes'],[],'compiler authority')
        same(snapshot['compiler_refs'],[],'compiler authority')
        ids=[select_id(nodes,pair[i]) for i in (0,2)]
        base={'repo':REPO,'kind':'calls','ids':ids,'site':[2,36],'provenance':'heuristic'}
        expected=[] if negative else [base]
        published={}; raw_files={}; occ=[]; raw_occ=[]
        for _,path,data,source in tables['file']:
            payload=json.loads(data)
            need(path not in published and payload['path']==path and source is None and payload.get('source') is None,'file authority')
            published[path]=payload['contentHash']
            for n in payload['nodes']:
                same(byid[n['id']],[n['filePath'],n['kind'],n['name'],n['startLine'],n['endLine']],'published node identity')
                same(n['filePath'],path,'published node owner')
            for e in payload['edges']:
                if [e['source'],e['target']]==ids:
                    same(path,pair[0][0],'wrong source file')
                    occ.append({'repo':REPO,'kind':e['kind'],'ids':ids,'pair':[pair[0],e['kind'],pair[2]],'site':[e['line'],e['column']],'provenance':e['provenance'],'metadata':e['metadata']})
        for _,_,data in tables['raw_cache']:
            payload=json.loads(data);path=payload['path'];need(path not in raw_files,'duplicate raw cache path')
            raw_files[path]=payload['contentHash']
            raw_occ.extend(e for e in payload['edges'] if [e['source'],e['target']]==ids)
        same(published,hashes,'published bytes');same(raw_files,hashes,'raw bytes')
        same(raw_occ,[],'raw selected relation');same(audit['raw_pair_occurrences'],raw_occ,'raw selected projection')
        same(occ,snapshot['occurrences'],'published projection')
        same(occ,[] if negative else [{**base,'pair':pair,'metadata':INTERFACE_METADATA}],'exact possible declaration')
        rel=[{'repo':r[0],'kind':r[3],'ids':r[1:3],'site':r[4:6],'provenance':r[6]} for r in tables['edge'] if r[1:3]==ids]
        same(rel,snapshot['relational'],'relational projection');same(rel,expected,'relational occurrence')
        virtual=[{'repo':r[0],'ids':r[1:3],'site':r[3:5]} for r in tables['virtual_site'] if r[1:3]==ids]
        same(snapshot['virtual_sites'],virtual,'virtual projection');same(virtual,[] if negative else [{'repo':REPO,'ids':ids,'site':[2,36]}],'virtual-site authority')
        direct=[r for r in tables['direct_call_site'] if r[1:3]==ids]
        same(snapshot['direct_sites'],direct,'direct projection');same(direct,[],'unexpected direct-site evidence')
        same(snapshot['source_lexeme'],{'path':pair[0][0],'site':[2,36],'text':pair[0][2]},'source identifier')
        replies=audit['walk_replies'];same([r['tool'] for r in replies],['callees','callers','impact','callGraph']+['impact-support']*3,'public reply inventory')
        walks=[]
        for (tool,root),r in zip([('callees',ids[0]),('callers',ids[1]),('impact',ids[1]),('callGraph',ids[0])],replies[:4],strict=True):
            walk=projected_walk(r['response'],tool,root,ids,snapshot)
            same(walk['occurrences'],[] if negative else [{**base,'semantics':'possible-virtual'}],'public relation')
            walks.append(walk)
        same(snapshot['walks'],walks,'public projection')
        links=[
            ([['service/UserService.java','interface','UserService',2,2],'contains',pair[0]],True,None),
            ([['service/impl/UserServiceImpl.java','class','UserServiceImpl',3,6],'contains',pair[2]],True,None),
            ([pair[2],'overrides',pair[0]],not negative,[5,2]),
            ([['bo/UserBO.java','method','toLogin2',7,7],'calls',pair[0]],True,[7,27]),
            ([['action/UserAction.java','method','toLogin2',7,7],'calls',['bo/UserBO.java','method','toLogin2',7,7]],True,[7,27]),
        ]
        supports=[]
        for i,(link,present,site) in enumerate(links):
            a,b=[select_id(nodes,link[j]) for j in (0,2)]
            rows=[r for r in tables['edge'] if r[1:4]==[a,b,link[1]]]
            wanted=[] if not present else [[REPO,a,b,link[1],*(site or [None,None]),'heuristic' if site else 'tree-sitter']]
            same(rows,wanted,'supporting relation')
            public=None
            if site:
                projection=projected_walk(replies[i+2]['response'],'impact',b,[a,b],snapshot)
                public=projection['occurrences']
                same(public,[] if not present else [{'repo':REPO,'kind':link[1],'ids':[a,b],'site':site,'provenance':'heuristic','semantics':None}],'supporting public relation')
            supports.append({'pair':link,'rows':rows,'public':public})
        same(snapshot['supporting'],supports,'supporting projection')
        lifecycle=audit['lifecycle']; publish=lifecycle['publish']; fresh=lifecycle['fresh']; noop=lifecycle['no_op']
        for result in (publish,fresh,noop):same(result['revision'],rev,'actual index revision')
        same(publish['published'],True,'change not published');same(fresh['published'],True,'fresh not published')
        same(noop['published'],False,'unexpected noop publication');same(noop['extracted'],0,'noop extraction')
        plain={k:v for k,v in snapshot.items() if k not in ('warm_fresh_equal','no_op')}
        plain={**plain,'audit':{k:v for k,v in audit.items() if k!='lifecycle'}}
        for field in ('fresh_observation_sha256','after_no_op_observation_sha256'):
            same(lifecycle[field],digest(plain),'full observation convergence digest')
        same(snapshot['warm_fresh_equal'],True,'fresh mismatch');same(snapshot['no_op'],True,'noop mismatch')
        pinned=lifecycle['pinned_predecessor']
        if previous is None:same(pinned,None,'unexpected pinned predecessor')
        else:
            need(rev!=previous['revision'],'edit did not change revision')
            same(pinned['revision'],previous['revision'],'predecessor revision')
            same(pinned['before'],pinned['after'],'pinned reader changed')
            same(pinned['before'],{**previous['audit']['tables'],'repo':[[REPO,previous['revision']]]},'previous persisted full inventory mismatch')
        previous=snapshot
    same(snapshots['literal']['revision'],snapshots['restored']['revision'],'restored revision')
    same(snapshots['literal']['audit']['tables'],snapshots['restored']['audit']['tables'],'restored DB')
    same(snapshots['literal']['walks'],snapshots['restored']['walks'],'restored graph walks')
    return {'rule':'interface-observation-audit','scope':'interface-only receipt schema; not raw/v1/v2 overall adjudication','pair':pair,'new_raw_credit':0}

def qualify_interface(raw_domains, legacy_case, observation, binary_sha, graph_sha):
    """Only interface disposition; outer evaluator must bind actual raw/v1 to this exact CLI."""
    evidence=audit_interface_observation(observation,binary_sha,graph_sha)
    plan=interface_plan();pair=evidence['pair']
    same({k:legacy_case[k] for k in ('id','suite','test')},{k:plan[k] for k in ('id','suite','test')},'wrong fixture')
    same(legacy_case['source_sha256'],plan['inputs'],'legacy input drift')
    need(set(legacy_case['domains'])==set(raw_domains)==set(plan['reference_domains']),'domain inventory')
    for name,reference in plan['reference_domains'].items():
        domain=legacy_case['domains'][name]
        same(domain['reference'],reference,'reference inventory changed')
        same(domain['missing'],[],'additional missing raw pair')
        facts={'reference':len(reference),'exact':len(reference),'relaxed':len(reference),'example_not_found':None}
        same(domain['raw_facts'],facts,'legacy raw facts')
        same(raw_domains[name],facts,'independent raw facts')
    same([v['name'] for v in legacy_case['variants']],[v['name'] for v in plan['variants']],'variant inventory')
    for v,o in zip(plan['variants'],legacy_case['variants'],strict=True):
        same(o['inputs'],v['inputs'],'legacy variant bytes')
        checks=[]
        for c in v['checks']:
            present=True if v['name']=='literal' and c['edge']==pair else c['present']
            checks.append({'edge':c['edge'],'endpoints_present':True,'graph':present,'public_root_exact':True,'public':present})
        same(o['checks'],checks,'legacy actual variant')
    return {'rule':'declared-interface-candidate','pair':pair,'raw_present':True,'domains':list(plan['reference_domains']),'classification':'possible-virtual','new_raw_credit':0}
