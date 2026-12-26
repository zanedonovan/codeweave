"""Actual P131 event source-bound diagnostic, no v2 or release decision.

Uses the reviewed literal selector and original index on an isolated checkout,
then actual current native index/sync and SDK reads. The supplied invoke callback
must own all children and fail on unqualified process lifecycles.
"""
from contextlib import closing
from hashlib import sha256
from pathlib import Path
import json
import sqlite3
import tempfile

from semantic_policy import PIN, key, need
from source_truth_v2 import (EVENT_ID, EVENT_SUITE_SHA, SELECTOR_SHA, EVENT_FILES,
    CORRECTED_FILES, FIXTURE_DRIVER_SHA, EVENT_MISSING, ANNOTATED, same)
from observe_source_truth_v2 import (REPO, digest, hashes, sqlite_observation,
    projected_walk, pinned_observation)


def reference_observation(db):
    with closing(sqlite3.connect(Path(db).resolve().as_uri()+'?mode=ro', uri=True)) as conn:
        conn.execute('BEGIN')
        nodes = [list(r) for r in conn.execute('SELECT id,file_path,kind,name,start_line,end_line FROM nodes ORDER BY id')]
        edges = [list(r) for r in conn.execute('SELECT source,target,kind,metadata FROM edges ORDER BY 1,2,3,4')]
    by_id = {r[0]:r[1:] for r in nodes}
    need(len(by_id)==len(nodes), 'duplicate original declaration ID')
    tagged = []
    for a,b,kind,metadata in edges:
        if json.loads(metadata or '{}').get('synthesizedBy') == 'spring-event':
            need(a in by_id and b in by_id, 'original event pair has missing endpoint')
            tagged.append([by_id[a],kind,by_id[b]])
    need(len(tagged)==4 and len(set(map(key,tagged)))==4, 'original four-pair inventory changed')
    need(sum(key(p)==key(EVENT_MISSING) for p in tagged)==1, 'original legacy missing-pair identity changed')
    found = []
    for pair in tagged:
        if key(pair)==key(EVENT_MISSING):continue
        a,kind,b=pair
        same(a, ['shop/OrderService.java','method','ship',5,8], 'original ship endpoint changed')
        need(kind=='calls' and b[1]=='method' and (b[0],b[2]) in ANNOTATED,
             'unexpected original annotation pair')
        found.append((b[0],b[2]))
    same(sorted(found), sorted(ANNOTATED), 'original annotated pair inventory changed')
    return sorted(tagged,key=key), {'nodes':nodes,'edges':edges,'tagged_event_pairs':tagged}


def event_variants(literal, fixture_driver, product_root):
    same(hashes(literal), EVENT_FILES, 'literal selected source changed')
    same(digest(fixture_driver), FIXTURE_DRIVER_SHA, 'fixture derivation driver changed')
    registry = product_root/'crates/indexer/tests/registry_fixtures/shop'
    actual = {name:(registry/Path(name).name).read_bytes().decode() for name in EVENT_FILES}
    same(actual,literal,'candidate fixture bytes differ from upstream selector')
    # Reproduce the exact deterministic edits from the hash-pinned reviewed
    # evidence.py/public.py. No dynamic execution of fixture source.
    base='package shop; import org.springframework.context.ApplicationEvent; public class DomainEvent extends ApplicationEvent { public DomainEvent(){super(new Object());} }\n'
    path='shop/OrderEvents.java';old='class OrderCancelledEvent { }'
    need(literal[path].count(old)==1,'corrected preimage changed')
    fixed={**literal,path:literal[path].replace(old,'class OrderCancelledEvent extends DomainEvent { }'),'shop/DomainEvent.java':base}
    same(hashes(fixed),CORRECTED_FILES,'corrected byte identity changed')
    removed=dict(fixed);del removed['shop/DomainEvent.java']
    return {'literal':literal,'corrected':fixed,
        'wrong_base':{**fixed,'shop/DomainEvent.java':base.replace('org.springframework.context.ApplicationEvent','other.ApplicationEvent')},
        'removed_base':removed,'other_module_only':{**removed,'unrelated/src/shop/DomainEvent.java':base},
        'duplicate_base':{**fixed,'unrelated/src/shop/DomainEvent.java':base},'restored':fixed}


def observe_events(db, files, pairs, call, sdk):
    snapshot=None;views={};replies=[];pair_views=[]
    for pair in pairs:
        view,ids=sqlite_observation(db,hashes(files),pair)
        if snapshot is None:
            snapshot={k:view[k] for k in ('inputs','published_inputs','revision','qualification_revision','nodes','compiler_nodes','compiler_refs','audit')}
            # This full census is common to all pair views.
            snapshot['audit']['walk_replies']=replies
        else:
            same(view['audit']['tables'],snapshot['audit']['tables'],'pair views measured different SQLite state')
            same(view['revision'],snapshot['revision'],'pair view publication changed')
        out={k:view[k] for k in ('occurrences','relational','virtual_sites','direct_sites')}
        out['pair']=pair;out['ids']=ids;out['walks']=[];out['raw_pair_occurrences']=view['audit']['raw_pair_occurrences']
        for tool,root in [('callees',ids[0]),('callers',ids[1]),('impact',ids[1]),('callGraph',ids[0])]:
            if (tool,root) not in views:
                args=('--depth','1') if tool=='impact' else ('--limit','64')
                answer=sdk(root) if tool=='callGraph' else call(tool,root,*args)
                views[tool,root]=answer;replies.append({'tool':tool,'root':root,'response':answer})
            out['walks'].append(projected_walk(views[tool,root],tool,root,ids,snapshot))
        pair_views.append(out)
    tables=snapshot['audit']['tables'];by_id={n['id']:n['natural'] for n in snapshot['nodes']}
    tagged=[]
    for _,path,data,_ in tables['file']:
        for e in json.loads(data)['edges']:
            if (e.get('metadata') or {}).get('synthesizedBy')=='spring-event':
                need(e['source'] in by_id and e['target'] in by_id,'unpublished spring event endpoint')
                tagged.append({'file':path,'pair':[by_id[e['source']],e['kind'],by_id[e['target']]],'edge':e})
    roots={p['ids'][0] for p in pair_views}
    snapshot['event_tagged']=tagged
    snapshot['publisher_calls']=[row for row in tables['edge'] if row[1] in roots and row[3]=='calls']
    snapshot['pair_views']=pair_views
    return snapshot


def run_event(cli,graph,upstream,selector,node,product_root,fixture_driver,invoke,work_parent,checkpoint=lambda report:None):
    cli,graph,upstream,selector,node,product_root,fixture_driver=(Path(p).resolve() for p in (cli,graph,upstream,selector,node,product_root,fixture_driver))
    suite=upstream/'__tests__/spring-event-synthesizer.test.ts';original_cli=upstream/'dist/bin/codegraph.js'
    subject={'binary_sha256':digest(cli),'graph_sha256':digest(graph),'suite_sha256':digest(suite),'selector_sha256':digest(selector)}
    same(subject['suite_sha256'],EVENT_SUITE_SHA,'original event suite changed');same(subject['selector_sha256'],SELECTOR_SHA,'selector changed')
    extras={'reference_cli_sha256':digest(original_cli),'node_sha256':digest(node),'fixture_driver_sha256':digest(fixture_driver)}
    report={'subject':subject,**extras,'snapshots':{}}
    with tempfile.TemporaryDirectory(prefix='p131-event-',dir=work_parent) as tmp:
        work=Path(tmp);home=work/'home';home.mkdir();src=work/'src';src.mkdir()
        original_src=work/'original';original_src.mkdir()
        env={'PATH':str(node.parent)+':/usr/bin:/bin','HOME':str(home),'XDG_CONFIG_HOME':str(home),'NO_COLOR':'1',
             'LLVM_PROFILE_FILE':'/dev/null','SPANNERCG_NO_UPDATE_CHECK':'1','DO_NOT_TRACK':'1','SPANNERCG_NO_WATCHDOG':'1',
             'SPANNERCG_NO_DAEMON':'1','SPANNERCG_KERNEL':'0','SPANNERCG_NO_WATCH':'1','SPANNERCG_WORKERS':'1'}
        def command(*args,stdin=None):return invoke([str(a) for a in args],work,env,stdin)
        def fence_reference():
            same(command('git','-C',upstream,'rev-parse','HEAD').decode().strip(),PIN,'reference revision changed')
            command('git','-C',upstream,'diff','--quiet','HEAD','--')
        fence_reference()
        samples=json.loads(command(node,selector,upstream,'--all-static'))
        selected=[s for s in samples if (s['suite'],s['test'])==EVENT_ID[1:3]]
        need(len(selected)==1,'event literal selector identity mismatch')
        filesets=event_variants(selected[0]['files'],fixture_driver,product_root)
        def source_map(folder):return {str(p.relative_to(folder)):digest(p) for p in folder.rglob('*') if p.is_file()}
        def write(folder,files):
            for path in folder.rglob('*'):
                if path.is_file() and str(path.relative_to(folder)) not in files:path.unlink()
            for path,body in files.items():
                dest=folder/path;dest.parent.mkdir(parents=True,exist_ok=True);dest.write_bytes(body.encode())
            same(source_map(folder),hashes(files),'source inventory mismatch')
        write(original_src,filesets['literal']);command(node,original_cli,'index',original_src,'--quiet')
        pairs,ref=reference_observation(original_src/'.spannercg/spannercg.db')
        for name,body in filesets['literal'].items():same(digest(original_src/name),sha256(body.encode()).hexdigest(),'original source changed')
        report['reference_pairs']=pairs;report['reference_audit']=ref;checkpoint(report)
        warm=work/'warm.db'
        def query(db,*args):return json.loads(command(cli,'--db',db,'--repo',REPO,'--json',*args))
        def observe(db,files):return observe_events(db,files,pairs,lambda *args:query(db,*args),
            lambda root:json.loads(command(graph,'callGraph',db,REPO,stdin=json.dumps({'id':root,'depth':1}).encode())))
        prior_revision=None;corrected_revision=None
        for name,files in filesets.items():
            write(src,files);pin=None
            if name=='literal':publish=query(warm,'index',src)
            else:
                with closing(sqlite3.connect(warm.resolve().as_uri()+'?mode=ro',uri=True)) as reader:
                    reader.execute('BEGIN');old=pinned_observation(reader)
                    same(old['repo'],[[REPO,prior_revision]],'unexpected pinned predecessor')
                    publish=query(warm,'sync',src);kept=pinned_observation(reader)
                    same(kept,old,'pinned predecessor changed during event sync')
                    pin={'revision':prior_revision,'before':old,'after':kept}
            before=observe(warm,files);same(publish['published'],True,'event edit did not publish')
            same(publish['revision'],before['revision'],'published event revision mismatch')
            need(before['revision']!=prior_revision,'event edit reused preceding revision');prior_revision=before['revision']
            if name=='corrected':corrected_revision=prior_revision
            if name=='restored':same(prior_revision,corrected_revision,'event restoration revision mismatch')
            fresh=work/(name+'.db');ref=query(fresh,'index',src);same(ref['revision'],before['revision'],'fresh event revision mismatch')
            fresh_snapshot=observe(fresh,files)
            before['warm_fresh_equal']=key(before)==key(fresh_snapshot)
            no_op=query(warm,'sync',src);after=observe(warm,files)
            before['no_op']=(no_op['published'] is False and no_op['extracted']==0 and no_op['revision']==prior_revision and
                key(after)==key({k:v for k,v in before.items() if k!='warm_fresh_equal'}))
            same(source_map(src),hashes(files),'event source changed during observation')
            before['audit']['lifecycle']={'publish':publish,'fresh':ref,'no_op':no_op,
                'fresh_observation_sha256':sha256(key(fresh_snapshot).encode()).hexdigest(),
                'after_no_op_observation_sha256':sha256(key(after).encode()).hexdigest(),'pinned_predecessor':pin}
            report['snapshots'][name]=before;checkpoint(report)
        literal=report['snapshots']['literal']
        report['missing_pairs']=[v['pair'] for v in literal['pair_views'] if not v['relational']]
        fence_reference()
        same({'binary_sha256':digest(cli),'graph_sha256':digest(graph),'suite_sha256':digest(suite),'selector_sha256':digest(selector)},subject,'event subject changed')
        same({'reference_cli_sha256':digest(original_cli),'node_sha256':digest(node),'fixture_driver_sha256':digest(fixture_driver)},extras,'event source tool changed')
    return report
