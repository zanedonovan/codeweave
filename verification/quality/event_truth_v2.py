"""Pure exact audit for the richer actual Spring event observation.
Not a measurement runner or an overall v2/release verdict.
"""
import json,re
from pathlib import PurePath
from source_truth_v2 import (same,same_inventory,need,key,require_subject,authenticated_compiler,
    EVENT_ID,EVENT_SUITE_SHA,EVENT_FILES,CORRECTED_FILES,EVENT_MISSING,ANNOTATED,
    FIXTURE_DRIVER_SHA,COMPILER_DRIVER_SHA,event_pairs)
from interface_truth_v2 import digest,select_id
from observe_source_truth_v2 import projected_walk,REPO

def verify_compiler(body,terminal):
    """Receipt hashes and actual subprocess logs remain outer custody checks."""
    result=authenticated_compiler(body);d=json.loads(body)
    same(terminal['status'],'pass','compile observer status')
    same(terminal['compiler_receipt_sha256'],result,'compile receipt identity')
    outcomes={'literal':False,'annotated_pojo':True,'subtype':True,'unrelated_ancestor':False,
        'invalid_visibility':False,'generic_method_is_not_override':False}
    same(terminal['outcomes'],outcomes,'compile outcome inventory')
    same({k:v['ok'] for k,v in d['outcomes'].items()},outcomes,'compile receipt outcomes')
    for name,expected in [('unrelated_ancestor','compiler.err.not.within.bounds'),('invalid_visibility','compiler.err.override.weaker.access'),('generic_method_is_not_override','compiler.err.does.not.override.abstract')]:
        need(any(expected in s for s in d['outcomes'][name]['diagnostics']),'wrong compiler negative')
    for clause in ('ApplicationListener<shop.OrderCancelledEvent>','(Lshop/OrderCancelledEvent;)V','(Lorg/springframework/context/ApplicationEvent;)V'):
        need(clause in d['compiled_contract'],'missing typed/erased compiler contract')
    pins=terminal['inputs']
    def pin_suffix(suffix,hash):
        same([v for p,v in pins.items() if p.endswith(suffix)],[hash],'compiler authority pin')
    pin_suffix('/verification/framework23/compiler.py',COMPILER_DRIVER_SHA)
    pin_suffix('/verification/framework23/evidence.py',FIXTURE_DRIVER_SHA)
    pin_suffix('/__tests__/spring-event-synthesizer.test.ts',EVENT_SUITE_SHA)
    for f,h in d['spring_sha256'].items():pin_suffix('/'+f,h)
    [child]=terminal['children']
    same(child['actual_rc'],0,'compiler observer process failed')
    same(child['guard'],None,'compiler guard')
    same(child['owned_drain'],True,'compiler drain')
    same(child['ownership_qualified'],True,'compiler ownership')
    same(child['adopted'],[],'compiler adoption')
    return result

def expected_hashes(name):
    hashes=dict(EVENT_FILES if name=='literal' else CORRECTED_FILES)
    if name=='wrong_base':hashes['shop/DomainEvent.java']='39f6141e91a9256fabcee81b5f504ce3cd387916737001e2f4a709116b2ae6c0'
    if name=='removed_base':del hashes['shop/DomainEvent.java']
    if name=='other_module_only':hashes['unrelated/src/shop/DomainEvent.java']=hashes.pop('shop/DomainEvent.java')
    if name=='duplicate_base':hashes['unrelated/src/shop/DomainEvent.java']=hashes['shop/DomainEvent.java']
    return hashes

def audit_event_observation(observation,body,compiler_terminal,binary_sha,graph_sha,reference_cli_sha):
    require_subject(observation,binary_sha,graph_sha,EVENT_SUITE_SHA)
    same(observation['fixture_driver_sha256'],FIXTURE_DRIVER_SHA,'fixture driver')
    need(isinstance(reference_cli_sha,str) and re.fullmatch('[a-f0-9]{64}',reference_cli_sha),'reference CLI identity')
    same(observation['reference_cli_sha256'],reference_cli_sha,'reference CLI identity')
    compiler_sha=verify_compiler(body,compiler_terminal)
    ra=observation['reference_audit'];ids={r[0]:r[1:] for r in ra['nodes']}
    need(len(ids)==len(ra['nodes']),'duplicate reference node ID')
    tagged=[]
    for a,b,kind,md in ra['edges']:
        if json.loads(md or '{}').get('synthesizedBy')=='spring-event':
            tagged.append([ids[a],kind,ids[b]])
    same(tagged,ra['tagged_event_pairs'],'reference projection');pairs=sorted(tagged,key=key)
    same(pairs,observation['reference_pairs'],'reference pairs');event_pairs(pairs)
    snapshots=observation['snapshots']
    same(list(snapshots),['literal','corrected','wrong_base','removed_base','other_module_only','duplicate_base','restored'],'event variants')
    previous=None
    for name,snapshot in snapshots.items():
        corrected=name in ('corrected','restored');hashes=expected_hashes(name)
        same(snapshot['inputs'],hashes,'input inventory');same(snapshot['published_inputs'],hashes,'published inventory')
        audit=snapshot['audit'];tables=audit['tables'];nodes=snapshot['nodes'];rev=snapshot['revision']
        need(isinstance(rev,str) and re.fullmatch(r'cg1-ast:[a-f0-9]{64}',rev),'revision shape')
        same(snapshot['qualification_revision'],rev,'qualification revision')
        need(set(tables)=={'file','node','edge','ref','raw_cache','virtual_site','direct_call_site','qualified_call_publication'},'audit table inventory')
        need(all(r[0]==REPO for rows in tables.values() for r in rows),'foreign persisted row')
        same(tables['qualified_call_publication'],[[REPO,rev]],'qualification publication')
        same(nodes,[{'id':r[1],'natural':r[2:7]} for r in tables['node']],'node inventory')
        need(len({n['id'] for n in nodes})==len(nodes),'duplicate node ID')
        byid={n['id']:n['natural'] for n in nodes}
        same(snapshot['compiler_nodes'],[r for r in tables['node'] if r[7] is not None],'compiler node projection')
        same(snapshot['compiler_refs'],[r for r in tables['ref'] if r[5] is not None],'compiler ref projection')
        same(snapshot['compiler_nodes'],[],'compiler authority');same(snapshot['compiler_refs'],[],'compiler authority')
        published={};raw_files={};all_edges=[];raw_edges=[]
        for _,path,data,source in tables['file']:
            payload=json.loads(data)
            need(path not in published and payload['path']==path and source is None and payload.get('source') is None,'file authority')
            published[path]=payload['contentHash']
            for n in payload['nodes']:
                same(byid[n['id']],[n['filePath'],n['kind'],n['name'],n['startLine'],n['endLine']],'published node identity')
                same(n['filePath'],path,'published node owner')
            all_edges.extend((path,e) for e in payload['edges'])
        for _,_,data in tables['raw_cache']:
            payload=json.loads(data);path=payload['path'];need(path not in raw_files,'duplicate raw cache path')
            raw_files[path]=payload['contentHash'];raw_edges.extend(payload['edges'])
        same(published,hashes,'published bytes');same(raw_files,hashes,'raw bytes')
        observed_tagged=[{'file':path,'pair':[byid[e['source']],e['kind'],byid[e['target']]],'edge':e} for path,e in all_edges if (e.get('metadata') or {}).get('synthesizedBy')=='spring-event']
        same(snapshot['event_tagged'],observed_tagged,'event-tagged projection')
        view_map={key(v['pair']):v for v in snapshot['pair_views']}
        same(list(view_map),list(map(key,pairs)),'pair view inventory')
        need(len(view_map)==len(snapshot['pair_views']),'duplicate pair view')
        replies={}
        for r in audit['walk_replies']:
            k=(r['tool'],r['root']);need(k not in replies,'duplicate public reply');replies[k]=r['response']
        used=set();expected_tagged=[];expected_calls=[];roots=set()
        for pair in pairs:
            ids=[select_id(nodes,pair[i]) for i in (0,2)];roots.add(ids[0]);legacy=pair==EVENT_MISSING
            want=corrected or not legacy
            line,event=(10,'OrderCancelledEvent') if legacy else (6,'OrderShippedEvent')
            site=f'shop/OrderService.java:{line}'
            meta={'synthesizedBy':'spring-event','eventType':f'shop.{event}','via':event,'dispatchAt':site,'registeredAt':site,
                'listenerContract':'ApplicationListener<ApplicationEvent subtype>' if legacy else 'annotated-payload',
                'registrationVerified':False,'deliveryVerified':False}
            base={'repo':REPO,'kind':'calls','ids':ids,'site':[line,8],'provenance':'heuristic'}
            view=view_map[key(pair)];same(view['ids'],ids,'pair IDs')
            occ=[{'repo':REPO,'kind':e['kind'],'ids':ids,'pair':[pair[0],e['kind'],pair[2]],'site':[e['line'],e['column']],'provenance':e['provenance'],'metadata':e['metadata']} for path,e in all_edges if [e['source'],e['target']]==ids and path==pair[0][0]]
            # No selected pair may be present under a different file.
            need(all(path==pair[0][0] for path,e in all_edges if [e['source'],e['target']]==ids),'wrong event source file')
            same(view['occurrences'],occ,'published projection');same(occ,[{**base,'pair':pair,'metadata':meta}] if want else [],'event authority')
            rel=[{'repo':r[0],'kind':r[3],'ids':r[1:3],'site':r[4:6],'provenance':r[6]} for r in tables['edge'] if r[1:3]==ids]
            same(view['relational'],rel,'relational projection');same(rel,[base] if want else [],'relational event occurrence')
            direct=[r for r in tables['direct_call_site'] if r[1:3]==ids];virtual=[r for r in tables['virtual_site'] if r[1:3]==ids]
            raw=[e for e in raw_edges if [e['source'],e['target']]==ids]
            same(view['direct_sites'],direct,'direct projection');same(direct,[],'unexpected direct-site evidence')
            same(view['virtual_sites'],virtual,'virtual projection');same(virtual,[],'unexpected virtual-site evidence')
            same(view['raw_pair_occurrences'],raw,'raw projection');same(raw,[],'unexpected raw extractor event relationship')
            walks=[]
            for tool,root in [('callees',ids[0]),('callers',ids[1]),('impact',ids[1]),('callGraph',ids[0])]:
                used.add((tool,root));walk=projected_walk(replies[tool,root],tool,root,ids,snapshot)
                same(walk['occurrences'],[{**base,'semantics':None}] if want else [],'public event occurrence')
                walks.append(walk)
            same(view['walks'],walks,'public projection')
            if want:
                expected_tagged.append({'file':pair[0][0],'pair':pair,'edge':{'source':ids[0],'target':ids[1],'kind':'calls','line':line,'column':8,'provenance':'heuristic','metadata':meta}})
                expected_calls.append([REPO,*ids,'calls',line,8,'heuristic'])
        need(set(replies)==used,'unexpected public reply inventory')
        same_inventory(observed_tagged,expected_tagged,'all tagged event inventory')
        publisher_calls=[r for r in tables['edge'] if r[1] in roots and r[3]=='calls']
        same(snapshot['publisher_calls'],publisher_calls,'publisher calls projection')
        same_inventory(publisher_calls,expected_calls,'whole publisher call inventory')
        # A public reply must not invent an additional publisher call outside
        # the selected natural pairs; outgoing depth-one views are complete.
        for (tool,root),reply in replies.items():
            found=[]
            for e in (reply['result'] if tool=='callGraph' else reply)['edges']:
                a,b=(e['source'],e['target']) if tool=='callGraph' else (e['from']['id'],e['to']['id'])
                if a in roots and e['kind']=='calls':
                    row=[REPO,a,b,e['kind'],e.get('line'),e.get('column'),e['provenance']]
                    need(row in expected_calls,'unbacked public publisher call')
                    same(e.get('semantics'),None,'unexpected public event semantics')
                    found.append(row)
            if tool in ('callees','callGraph') and root in roots:
                same_inventory(found,[r for r in expected_calls if r[1]==root],'complete outgoing publisher call view')
        life=audit['lifecycle'];publish=life['publish'];fresh=life['fresh'];noop=life['no_op']
        for v in (publish,fresh,noop):same(v['revision'],rev,'actual index revision')
        same(publish['published'],True,'change not published');same(fresh['published'],True,'fresh not published');same(noop['published'],False,'unexpected noop publication');same(noop['extracted'],0,'noop extraction')
        plain={k:v for k,v in snapshot.items() if k not in ('warm_fresh_equal','no_op')}
        plain={**plain,'audit':{k:v for k,v in audit.items() if k!='lifecycle'}}
        for field in ('fresh_observation_sha256','after_no_op_observation_sha256'):same(life[field],digest(plain),'full observation convergence digest')
        same(snapshot['warm_fresh_equal'],True,'fresh mismatch');same(snapshot['no_op'],True,'noop mismatch')
        pin=life['pinned_predecessor']
        if previous is None:same(pin,None,'unexpected pinned predecessor')
        else:
            need(rev!=previous['revision'],'edit did not change revision')
            same(pin['revision'],previous['revision'],'predecessor revision')
            same(pin['before'],pin['after'],'pinned reader changed')
            same(pin['before'],{**previous['audit']['tables'],'repo':[[REPO,previous['revision']]]},'previous persisted full inventory mismatch')
        previous=snapshot
    same(snapshots['corrected']['revision'],snapshots['restored']['revision'],'restored revision')
    same(snapshots['corrected']['audit']['tables'],snapshots['restored']['audit']['tables'],'restored DB')
    same(snapshots['corrected']['pair_views'],snapshots['restored']['pair_views'],'restored public views')
    missing=[v['pair'] for v in snapshots['literal']['pair_views'] if not v['relational']]
    same(missing,[EVENT_MISSING],'literal missing pair inventory');same(observation['missing_pairs'],missing,'missing projection')
    return {'rule':'event-observation-audit','scope':'event-only actual receipt schema; not raw/v1/v2 overall adjudication','pair':EVENT_MISSING,'compiler_receipt_sha256':compiler_sha,'new_raw_credit':0}

def qualify_event(raw_case,observation,body,compiler_terminal,binary_sha,graph_sha,reference_cli_sha):
    evidence=audit_event_observation(observation,body,compiler_terminal,binary_sha,graph_sha,reference_cli_sha)
    same((raw_case['suite'],raw_case['test']),EVENT_ID[1:3],'wrong raw fixture')
    same(raw_case['files'],EVENT_FILES,'literal raw inputs')
    same(raw_case['rust'],'indexed','native not indexed');same(raw_case['upstream'],'indexed','reference not indexed')
    same(raw_case['observed'],{'spring-event':{'reference':4,'found_in_rust':3,'found_ignoring_symbol_ranges':3,'both_symbol_names_present':4,'one_missing':EVENT_MISSING}},'raw event mismatch changed')
    same(raw_case['port_labelled'],{'spring-event':{'total':3,'not_in_reference_graph':0,'one_extra':None}},'raw labels changed')
    return {'rule':'legacy-event-invalid-bound','pair':EVENT_MISSING,'raw_present':False,'identity':EVENT_ID,'compiler_receipt_sha256':evidence['compiler_receipt_sha256'],'new_raw_credit':0}
