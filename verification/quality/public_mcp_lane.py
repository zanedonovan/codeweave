"""Dedicated public MCP lane helpers. Shared dispatch integration intentionally pending."""
import hashlib
import json
from pathlib import Path
import context_archive_lane as CL
import library_probe as L
import public_mcp_profiles as P
import public_mcp_extra_manifest as E

REQUESTS={
 **E.REQUESTS,
 ('node-file-view.test.ts',66):{'file':'b.ts'},
 ('node-file-view.test.ts',76):{'file':'a.ts'},
 ('node-file-view.test.ts',82):{'file':'big.ts','offset':1000,'limit':3},
 ('node-file-view.test.ts',90):{'file':'a.ts','offset':9999},
 ('node-file-view.test.ts',95):{'file':'big.ts'},
 ('node-file-view.test.ts',102):{'file':'application.properties'},
 ('node-file-view.test.ts',108):{'file':'a.ts','symbolsOnly':True},
 ('node-file-view.test.ts',116):{'symbol':'helper','includeCode':True},
 ('node-file-view.test.ts',122):{'file':'does-not-exist.ts'},
 ('explore-blast-radius.test.ts',84):{'query':'target'},
 ('explore-blast-radius.test.ts',97):{'query':'deepHelper'},
 ('explore-blast-radius.test.ts',108):{'query':'untestedHelper'},
 ('explore-blast-radius.test.ts',117):{'query':'lonelyLeaf'},
 ('explore-corroboration-ranking.test.ts',110):{'query':'item service'},
 ('explore-corroboration-ranking.test.ts',120):{'query':'DataService read load'},
 ('explore-nl-stopword-collision.test.ts',109):{'query':'how does the upgrade flow check the latest version'},
 ('explore-nl-stopword-collision.test.ts',120):{'query':'check drain fire'},
 ('explore-nl-stopword-collision.test.ts',128):{'query':'runUpgrade'},
 ('field-name-retrieval.test.ts',89):{'query':'profileInfo isTrialEligible quotaInfo billingMethod'},
 ('field-name-retrieval.test.ts',103):{'query':'getBillingMethod'},
 ('dynamic-boundaries.test.ts',160):{'query':'routeSave onSave'},
 ('dynamic-boundaries.test.ts',192):{'query':'route onSave'},
 ('dynamic-boundaries.test.ts',215):{'query':'route processPayment'},
 ('dynamic-boundaries.test.ts',235):{'query':'completeCheckout settleInvoice'},
 ('dynamic-boundaries.test.ts',272):{'query':'stepOne stepThree'},
 ('dynamic-boundaries.test.ts',287):{'query':'process handle_save'},
 ('dynamic-boundaries.test.ts',365):{'query':'processRunExecutionData executeNode execute'},
 ('dynamic-boundaries.test.ts',379):{'query':'stepOne stepThree'},
 ('dynamic-boundaries.test.ts',394):{'query':'processRunExecutionData executeNode execute'},
 **{('explore-output-budget.test.ts',n):{'query':'Session method helper'} for n in (204,212,222,230,243,252)},
}
DYNAMIC_FILES={160:{'src/router.ts','src/handlers.ts'},192:{'src/bus.ts','src/handlers.ts'},215:{'src/bus.ts'},235:{'src/bus.ts','src/billing.ts','src/checkout.ts'},272:{'src/pipeline.ts'},287:{'src/service.py'},365:{'src/nodes.ts','src/registry.ts','src/engine.ts'},379:{'src/pipeline.ts'},394:{'src/nodes.ts','src/registry.ts','src/engine.ts'}}
BUDGET_FILES={'src/session.ts',*('src/support'+str(i)+'.ts' for i in range(5))}
TRACE_LIMIT=32*1024*1024
def need(ok,message):
    if not ok:raise ValueError(message)
def environment(root):
    need(root.name in ('reference','native'),'wrong public MCP lane')
    out={'PUBLIC_MCP_ASSERTIONS':str(root/P.COUNT_NAME)}
    if root.name=='native':out['PUBLIC_MCP_TRACE']=str(root/P.TRACE_NAME)
    return out
def augment(observations,raw,expected):
    ceilings=[dict(r,expect_sites=E.EXPANDED.get((r['file'],r['line']),r['expect_sites'])+P.HELPER_ASSERTIONS.get((r['file'],r['line']),0)) for r in expected]
    rows=CL.augment(observations,raw,ceilings)
    for r in expected:
        k=(r['file'],r['title']);key=(r['file'],r['line'])
        if key in E.REQUESTS and rows[k]['status']=='passed':
            need(rows[k]['observed_assertion_calls']==E.EXPANDED.get(key,r['expect_sites']),'incomplete passed extra original body')
    helper={(r['file'],r['title']):P.HELPER_ASSERTIONS.get((r['file'],r['line']),0) for r in expected}
    return {k:dict(row,observed_body_assertion_calls=max(0,row['observed_assertion_calls']-helper[k]),
        asserted=row['observed_assertion_calls']>helper[k]) for k,row in rows.items()}
def sha(text):return hashlib.sha256(text.encode()).hexdigest()
def decode(raw):
    need(isinstance(raw,bytes) and len(raw)<=TRACE_LIMIT and (not raw or raw.endswith(b'\n')),'incomplete public MCP trace')
    return [L.unique_json(line) for line in raw.splitlines()]
def private_path(p,root):
    p=Path(p);return p.is_absolute() and p!=root and p.is_relative_to(root) and all(x not in ('..','.') for x in p.parts)
def valid_source(source):
    return isinstance(source,dict) and 0<len(source)<=128 and all(
       isinstance(k,str) and not Path(k).is_absolute() and all(x not in ('..','.') for x in Path(k).parts) and
       isinstance(v,str) and len(v)==64 and all(c in '0123456789abcdef' for c in v) for k,v in source.items())
def read_trace(path):
    size=path.lstat().st_size
    return L.held_output_log(path,TRACE_LIMIT,size,retain=True)[1]
def trace(raw,expected,root):
    """Match exact actual wire frames and source/revision, not asserted answers."""
    wanted={r['title']:r for r in expected}
    need(len(wanted)==len(expected),'duplicate public MCP title')
    result={};dynamic_roots=set();dynamic_dbs=set();budget_subject=None;lookup_roots=set();lookup_dbs=set();adaptive_subject=None;extra_pids=set()
    for row in decode(raw):
        title=row['title'];need(title in wanted and title not in result,'duplicate/foreign public MCP call')
        case=wanted[title];key=(case['file'],case['line'])
        name='spannercg_node' if key[0] in ('node-file-view.test.ts',E.LOOKUP) else 'spannercg_explore'
        extra=key in E.REQUESTS
        all_tools=name=='spannercg_node' or extra
        expected_adaptive=key==(E.ADAPTIVE,333)
        expected_flag=key==('explore-output-budget.test.ts',230)
        need(set(row)==({'title','sourceRoot','db','source','publication','revision','persistedBefore','persistedAfter',
            'archiveArgs','sent','received','stderr','stdoutBytes','stderrBytes','rc','response_sha256','pid','executable'}|({'lineNumbers'} if expected_flag else set())|({'fixturePolicy','fixtureSource'} if extra else set())|({'adaptive'} if expected_adaptive else set())),'unexpected public MCP trace fields')
        if expected_flag:need(row['lineNumbers']=='0','wrong original line-number flag')
        if expected_adaptive:need(row['adaptive']=='0','wrong original adaptive flag')
        need(type(row['pid']) is int and row['pid']>0 and row['executable']==str(root.parent/'codeweave'),'foreign session executable or pid')
        db=row['db'];src=row['sourceRoot']
        need(private_path(db,root/'temp') and private_path(src,root/'temp') and Path(db).name=='index.sqlite' and not Path(db).is_relative_to(Path(src)),'foreign source or DB')
        need(valid_source(row['source']) and isinstance(row['revision'],str) and row['revision'].startswith('cg1-ast:'),'invalid source/revision')
        saved={'repo':[{'revision':row['revision']}],'files':row['source']}
        need(row['persistedBefore']==row['persistedAfter']==saved,'changed persisted source/revision')
        if extra:
            policy,full,admitted=E.fixture(key)
            need(row['fixturePolicy']==policy and row['fixtureSource']==full and row['source']==admitted,'wrong exact extra fixture/policy')
            need(row['pid'] not in extra_pids,'reused extra session pid')
            extra_pids.add(row['pid'])
            if key[0]==E.LOOKUP:
                need(db not in lookup_dbs and src not in lookup_roots,'reused lookup publication')
                lookup_dbs.add(db);lookup_roots.add(src)
            else:
                identity=(db,src,row['revision'],row['source'],row['publication'])
                if adaptive_subject is None:adaptive_subject=identity
                need(adaptive_subject==identity,'adaptive cases did not share the one original publication')
        if key[0]=='dynamic-boundaries.test.ts':
            need(set(row['source'])==DYNAMIC_FILES[key[1]] and db not in dynamic_dbs and src not in dynamic_roots,'wrong or reused dynamic fixture')
            dynamic_dbs.add(db);dynamic_roots.add(src)
        if key[0]=='explore-output-budget.test.ts':
            need(set(row['source'])==BUDGET_FILES,'wrong budget fixture roster')
            identity=(db,src,row['revision'],row['source'],row['publication'])
            if budget_subject is None:budget_subject=identity
            need(budget_subject==identity,'budget cases did not share the one original publication')
        prefix=['--db',db,'--repo','controlled']
        pub=row['publication'];need(set(pub)=={'argv','stdout','stderr','rc','value'} and type(pub['rc']) is int and pub['rc']==0 and pub['argv']==[*prefix,'--json','index',src],'wrong actual index invocation')
        need(L.unique_json(pub['stdout'].encode())==pub['value'] and pub['value']['revision']==row['revision'] and pub['value']['repo']=='controlled' and pub['value']['published'] is True,'wrong actual index publication')
        need(row['archiveArgs']==[*prefix,'serve','--mcp',*(['--tools','all'] if all_tools else [])],'wrong native profile')
        want=[{'jsonrpc':'2.0','id':1,'method':'initialize','params':{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'public-navigation-replay','version':'1'}}},
              {'jsonrpc':'2.0','method':'notifications/initialized'},
              {'jsonrpc':'2.0','id':2,'method':'tools/list','params':{}},
              {'jsonrpc':'2.0','id':3,'method':'tools/call','params':{'name':name,'arguments':REQUESTS[key]}}]
        need(row['sent']==want and len(row['received'])==3,'wrong public MCP semantic invocation')
        messages=[L.unique_json(t.encode()) for t in row['received']]
        for i,r in enumerate(messages,1):
            need(r.get('jsonrpc')=='2.0' and type(r.get('id')) is int and r['id']==i and 'result' in r and 'error' not in r,'wrong response identity')
        need(messages[0]['result']['protocolVersion']=='2025-11-25','wrong actual protocol')
        tools=messages[1]['result']['tools'];names=[x['name'] for x in tools]
        need(len(names)==len(set(names)) and name in names and (all_tools or names==[name]),'wrong actual catalog')
        answer=messages[2]['result'];content=answer['content']
        need(answer.get('isError') is not True and len(content)==1 and content[0]['type']=='text','missing actual result')
        payload=content[0]['text'];data=L.unique_json(payload.encode())
        need(sha(payload)==row['response_sha256'] and isinstance(data,dict) and data['repo']=='controlled' and data['revision']==row['revision'] and len(data)>2,'foreign/empty response')
        if key[0]==E.LOOKUP and key[1] not in (166,218):
            need(isinstance(data.get('nodes'),list),'missing actual native lookup nodes')
        need(type(row['rc']) is int and row['rc']==0 and type(row['stdoutBytes']) is int and
             row['stdoutBytes']==sum(len(t.encode())+1 for t in row['received']) and
             type(row['stderrBytes']) is int and row['stderrBytes']==len(row['stderr'].encode()),'unclean/extra MCP stream')
        result[title]=row
    return result
def qualification(case,reference,native,wire):
    identity=(case['file'],case['line'])
    if identity in P.PRESENTATION_ONLY and native['status']=='passed':return P.PRESENTATION_ONLY[identity]
    if reference.get('observed_body_assertion_calls',0)<=0 or native.get('observed_body_assertion_calls',0)<=0:return 'no original body assertion after helper'
    if wire is None:return 'no complete actual public MCP session'
    return None

import shutil
base=CL.base
HERE=Path(__file__).resolve().parent
V=HERE.parent
def lane(work,upstream,exe,port,pinned,*,pattern,expected,profile,vitest_runner=None):
    need(vitest_runner is not None,'public MCP requires authenticated owned Vitest runner')
    spec=P.profiles()[profile]
    need(set(pinned)==set(spec['sources']),'unexpected pinned public MCP sources')
    root=work/('native' if port else 'reference')
    tests=root/'__tests__';tests.mkdir(parents=True)
    (root/'node_modules').symlink_to(upstream/'node_modules')
    if not port:(root/'src').symlink_to(upstream/'src')
    for f,raw in pinned.items():(tests/(f+'.test.ts')).write_bytes(raw)
    if port:
        for target,source in spec['copies'].items():shutil.copyfile(V/source,root/target)
    else:
        # State helper is part of the recorder, not a reference source alias.
        shutil.copyfile(HERE/'public-mcp-state.mjs',root/'public-mcp-state.mjs')
    shutil.copyfile(HERE/'public_mcp_assertions.mjs',root/'assertions.mjs')
    bodies=['__tests__/'+f+'.test.ts' for f in spec['sources']]
    aliases=[{'find':a,'replacement':str(root/'adapter.mjs')} for a in spec['aliases']] if port else []
    (root/'vitest.config.mjs').write_text('export default '+json.dumps({'resolve':{'alias':aliases},
        'test':{'include':bodies,'setupFiles':['./assertions.mjs'],'testTimeout':45000,'hookTimeout':90000,'cache':False,
                'maxWorkers':1,'minWorkers':1,'fileParallelism':False}}))
    home=root/'home';home.mkdir();temp=root/'temp';temp.mkdir()
    gitconfig=home/'.gitconfig';gitconfig.write_text('[user]\n name=fixture\n email=fixture@localhost\n')
    env=dict(HOME=str(home),TMPDIR=str(temp),XDG_CONFIG_HOME=str(home),XDG_CACHE_HOME=str(home/'cache'),
             VITE_USER_NODE_ENV='test',GIT_CONFIG_GLOBAL=str(gitconfig),GIT_CONFIG_NOSYSTEM='1',
             CODEWEAVE_BODY_BINARY=str(exe),SPANNERCG_KERNEL='0',SPANNERCG_NO_DAEMON='1',
             SPANNERCG_NO_WATCH='1',SPANNERCG_WORKERS='1',NO_COLOR='1',**environment(root))
    out=root/'result.json'
    result=vitest_runner(['node',upstream/'node_modules/vitest/vitest.mjs','run','--root',root,
                     '--config',root/'vitest.config.mjs','--reporter=json','--outputFile',out,
                     '--testNamePattern',pattern,*bodies],env=env,cwd=root,capture_output=True,timeout=240)
    need(out.is_file() and not out.is_symlink(),'missing public MCP reporter')
    rows=base.checked_cases(json.loads(out.read_text()),result.returncode,(result.stderr+result.stdout).decode(errors='replace'),work,len(expected),tuple(spec['sources']))
    rows=augment(rows,CL.read_counts(root/P.COUNT_NAME),expected)
    if port:
        receipt=root/P.TRACE_NAME
        wire=trace(read_trace(receipt),expected,root)
        rows={k:dict(v,observed_public_session=k[1] in wire) for k,v in rows.items()}
    return rows
