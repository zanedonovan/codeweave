"""Validate actual bounded native worktree topology/stdio receipts, not expected answers."""
import base64
import json
from pathlib import Path
import library_probe as L
import whole_body as Q
SESSION_LOG='worktree-session.jsonl'
LIMIT=2*1024*1024
TOPOLOGY_COUNTS={74:1,81:2,86:1,92:1,96:1,102:3,108:1,334:3,343:2,349:2,358:3}
CALLS={157:['spannercg_search'],167:['spannercg_search'],173:['spannercg_status'],
       181:['spannercg_search','spannercg_explore'],254:['spannercg_status']}
LIVE_REBIND='same live native stdio index rebind unavailable; no restarted session credit'
SCOPE='archive-cli; local topology and same-session native rmcp stdio; no cache or live-rebind equivalence'

def private(root,p):
    Q.need(isinstance(p,str),'invalid private worktree receipt path')
    value=Path(p)
    Q.need(value.is_absolute() and str(value)==p and '..' not in value.parts and value!=root and value.is_relative_to(root),'foreign worktree receipt path')
    return value

def unique_frame(text):
    Q.need(isinstance(text,str) and 0<len(text.encode())<=512*1024,'invalid MCP raw frame size')
    frame=L.unique_json(text)
    Q.need(isinstance(frame,dict) and frame.get('jsonrpc')=='2.0','invalid MCP frame')
    return frame

def topology(root,event):
    Q.need(set(event)=={'kind','title','start','index','result'},'wrong topology receipt shape')
    private(root,event['start']);private(root,event['index'])
    result=event['result']
    Q.need(set(result)=={'working','indexed','mismatch','warning'},'invalid topology output inventory')
    for t in (result['working'],result['indexed']):
        if t is not None:
            Q.need(set(t)=={'root','commonDir'},'invalid Git root fields')
            private(root,t['root']);private(root,t['commonDir'])
    m=result['mismatch']
    if m is None:Q.need(result['warning'] is None,'unbound topology notice')
    else:
        Q.need(set(m)=={'worktreeRoot','indexRoot'} and isinstance(result['warning'],str),'invalid topology notice')
        private(root,m['worktreeRoot']);private(root,m['indexRoot'])

def session_calls(root,session,expected,*,passed):
    """Require one actual child, exact sequential protocol, complete successful responses."""
    start=session['open'];end=session.get('close')
    Q.need(end is not None and end['pid']==start['pid'],'missing exact session close')
    Q.need(type(end['code']) is int and end['code']==0 and end['signal'] is None and end['forced'] is False
           and end['tail_bytes']==0,'unqualified actual MCP process close')
    order=session['frames'];cursor=0
    def request(method,params,id=None):
        nonlocal cursor
        Q.need(cursor<len(order) and order[cursor]['kind']=='request','missing actual MCP request')
        frame=unique_frame(order[cursor]['frame']);cursor+=1
        wanted={'jsonrpc':'2.0','method':method}
        if params is not None:wanted['params']=params
        if id is not None:wanted['id']=id
        Q.need(frame==wanted,'wrong actual MCP request')
    def response(id):
        nonlocal cursor
        Q.need(cursor<len(order) and order[cursor]['kind']=='response','missing actual MCP response')
        frame=unique_frame(order[cursor]['frame']);cursor+=1
        Q.need(set(frame)=={'jsonrpc','id','result'} and type(frame['id']) is int and frame['id']==id,'wrong actual MCP response')
        return frame['result']
    request('initialize',{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'worktree-verifier','version':'1'}},1)
    hello=response(1)
    Q.need(hello['protocolVersion']=='2025-11-25' and hello['serverInfo']['name']=='codeweave','wrong negotiated server')
    request('notifications/initialized',None)
    request('tools/list',{},2);tools=response(2)['tools'];names=[t['name'] for t in tools]
    Q.need(len(set(names))==len(names) and all(n in names for n in expected),'missing or repeated MCP tool')
    actual=[]
    for i,tool in enumerate(expected,3):
        if cursor==len(order) and not passed:break
        request('tools/call',{'name':tool,'arguments':{} if tool=='spannercg_status' else {'query':'mainOnly'}},i)
        reply=response(i)
        Q.need(isinstance(reply.get('content'),list) and reply['content'] and not reply.get('isError'),'actual MCP tool refusal')
        Q.need(all(isinstance(t,dict) and t.get('type')=='text' and isinstance(t.get('text'),str) for t in reply['content']),'invalid MCP tool content')
        actual.append(tool)
    Q.need(cursor==len(order) and actual and (not passed or actual==expected),'incomplete/unexpected same-session tool sequence')
    return actual

def classify(raw,root,expected,observations):
    """Return only explicit per-body unavailable reasons; keep raw bytes unchanged."""
    Q.need(isinstance(raw,bytes) and 0<len(raw)<=LIMIT and raw.endswith(b'\n'),'invalid worktree raw receipt extent')
    rows=[L.unique_json(line) for line in raw.splitlines()]
    Q.need(len(rows)<=512 and rows[0]=={'kind':'registry','version':1},'missing actual session registry')
    names={r['title']:r for r in expected}
    Q.need(len(names)==len(expected),'duplicate worktree expected title')
    tree_root=root/'temp';sessions={};by_title={};counts={};reasons={}
    Q.need(isinstance(rows[-1],dict) and set(rows[-1])=={'kind','sessions'} and rows[-1]['kind']=='complete' and type(rows[-1]['sessions']) is int,'missing actual session completion')
    for e in rows[1:-1]:
        Q.need(isinstance(e,dict),'invalid worktree event')
        kind=e['kind']
        if kind=='topology':
            Q.need(e['title'] in names and names[e['title']]['line'] in TOPOLOGY_COUNTS,'unexpected actual topology operation')
            topology(tree_root,e)
            counts[e['title']]=counts.get(e['title'],0)+1
        elif kind=='open':
            Q.need(set(e)=={'kind','sid','title','pid','binary','argv','path','git_protocol'} and type(e['sid']) is int and e['sid']==len(sessions)+1 and
                   type(e['pid']) is int and e['pid']>0 and e['title'] in names and names[e['title']]['line'] in CALLS and e['title'] not in by_title,'invalid/duplicate actual worktree session')
            Q.need(e['binary']==str(root.parent/'codeweave') and e['path']=='' and e['git_protocol']=='file','wrong actual native server launch authority')
            argv=e['argv'];Q.need(isinstance(argv,list) and len(argv)==12 and argv[0]=='--db' and argv[2:9]==['--repo','r','serve','--mcp','--tools','all','--project-root'] and argv[10]=='--worktree-start','wrong actual native server argv')
            db=private(tree_root,argv[1]);index=private(tree_root,argv[9]);start=private(tree_root,argv[11]);source_line=names[e['title']]['line']
            Q.need(db.parent.parent==tree_root and db.parent.name.startswith('checkout-index-') and db.name=='native.sqlite' and
                   index.parent==tree_root and index.name.startswith('cg-wt-926-' if source_line==254 else 'cg-wt-tool-') and
                   start==(index if source_line==167 else index/'wt'),'wrong original fixture archive/root/start')
            sessions[e['sid']]={'open':e,'frames':[]};by_title[e['title']]=e['sid']
        elif kind in ('request','response'):
            Q.need(set(e)=={'kind','sid','frame'} and type(e['sid']) is int and e['sid'] in sessions and 'close' not in sessions[e['sid']],'unowned/closed MCP frame')
            sessions[e['sid']]['frames'].append(e)
        elif kind=='close':
            Q.need(set(e)=={'kind','sid','pid','code','signal','forced','stderr','tail_bytes'} and type(e['sid']) is int and e['sid'] in sessions and 'close' not in sessions[e['sid']],'unowned/duplicate session close')
            Q.need(type(e['pid']) is int and e['pid']==sessions[e['sid']]['open']['pid'] and
                type(e['forced']) is bool and type(e['tail_bytes']) is int and 0<=e['tail_bytes']<=512*1024 and
                isinstance(e['stderr'],str) and len(base64.b64decode(e['stderr'],validate=True))<=128*1024,'invalid worktree process close evidence')
            sessions[e['sid']]['close']=e
        else:raise ValueError('unknown worktree event')
    Q.need(rows[-1]['sessions']==len(sessions) and all('close' in s for s in sessions.values()),'incomplete worktree child inventory')
    for title,row in names.items():
        key=(row['file'],title);passed=observations[key]['status']=='passed';line=row['line']
        if line in TOPOLOGY_COUNTS:
            actual=counts.get(title,0)
            if actual<1 or actual>TOPOLOGY_COUNTS[line] or passed and actual!=TOPOLOGY_COUNTS[line]:
                reasons[key]='missing or incomplete actual topology operation'
        elif line in CALLS:
            if title not in by_title:reasons[key]='missing actual worktree MCP session'
            else:
                try:session_calls(tree_root,sessions[by_title[title]],CALLS[line],passed=passed)
                except (ValueError,TypeError,KeyError,AttributeError) as error:reasons[key]='unqualified actual worktree MCP session: '+str(error)
            if line==254:reasons[key]=LIVE_REBIND
        else:raise ValueError('unexpected worktree declaration')
    return reasons
