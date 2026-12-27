"""Actual local portal navigation, official rmcp reader and authenticated HTTP checks."""
import argparse, http.client, hashlib, json, os, re, secrets, select, sqlite3, subprocess, sys, tempfile, urllib.error, urllib.parse, urllib.request
from pathlib import Path
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent/'quality'))
from public_mcp import session,stop_http,owned_cli,process_receipt,fixture_inventory
def sha(p):
    with open(p,'rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def run(cli,out):
    subject=sha(cli);checks={};witness={};processes=[]
    harness={str(p.relative_to(HERE.parent)):sha(p) for p in (Path(__file__),HERE.parent/'quality/public_mcp.py')}
    def ck(label,ok):
        if label in checks:raise ValueError('duplicate control')
        checks[label]=bool(ok)
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w).resolve();home=tmp/'home';home.mkdir()
        env={k:v for k,v in os.environ.items() if not k.startswith(('CODEWEAVE_','SPANNERCG_'))}
        env.update(HOME=str(home),XDG_CONFIG_HOME=str(home/'config'),XDG_CACHE_HOME=str(home/'cache'));env.setdefault('LLVM_PROFILE_FILE',str(tmp/'p-%m-%p.profraw'))
        root=tmp/'project';root.mkdir();(root/'deps').mkdir();other=tmp/'foreign';other.mkdir();db=tmp/'graph.sqlite'
        fixtures={
            'first.ts':"export function dispatchItem(n:number):number {\n  return n > 0 ? dispatchItem(n-1) : 0;\n}\n",
            'deps/second.ts':"export function dispatchItem(n:number):number { return n * 2; }\n",
            'callers.ts':"import { dispatchItem as first } from './first';\nimport { dispatchItem as second } from './deps/second';\nexport function firstCaller(n:number) {\n  first(n);\n  return first(n);\n}\nexport function secondCaller(n:number) { return second(n); }\n",
            'model.ts':'export interface Payload { x:number }\n',
            'type-use.ts':"import type { Payload } from './model';\nexport function consume(p:Payload):number { return p.x; }\n",
            'application.yml':'receipts:\n  token: benignPortalValueMustStayPrivate\n',
            'wide.ts':'export function bounded(){return 1;}\n'+''.join(f'export function caller{i}() {{ return bounded(); }}\n' for i in range(40)),
            'roots.ts':'\n'.join(f'export class Parent{i} {{ sameRoot() {{ return {i}; }} }}' for i in range(12)),
            'large.ts':'export function tooBig() { return "'+'X'*40000+'"; }\n'
        }
        for f,body in fixtures.items():(root/f).write_text(body)
        (other/'first.ts').write_text('export function dispatchItem(){ return 999; }\n')
        (other/'foreign.ts').write_text('export function foreignMarker(){return 777;}\n')
        hashes=fixture_inventory(root);foreign_hashes=fixture_inventory(other)
        def cmd(repo,*args,ok=True):
            pid,r=owned_cli([cli,'--db',db,'--repo',repo,'--json',*args],cwd=tmp,env=env,timeout=80)
            process_receipt(processes,pid,'cli',r.returncode)
            if ok and r.returncode:raise ValueError('CLI '+r.stderr.decode()[-1500:])
            return json.loads(r.stdout) if ok else r.returncode
        for repo,folder,retain in [('saved',root,True),('metadata',root,False),('other',other,True)]:
            cmd(repo,'index',folder,*(['--store-source'] if retain else []))
        token=tmp/'token';token.write_text(secrets.token_urlsafe(34));token.chmod(0o600);auth={'Authorization':'Bearer '+token.read_text()}
        process=subprocess.Popen([cli,'--db',db,'http','--dashboard','--listen','127.0.0.1:0','--token-file',token],cwd=tmp,env=env,stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,text=True)
        opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
        try:
            if not select.select([process.stderr],[],[],25)[0]:raise TimeoutError('no HTTP server')
            url=re.search(r'(http://127\.0\.0\.1:[0-9]+)/mcp',process.stderr.readline())[1]
            def get(path='/dashboard',args=None,headers=auth):
                qs='?'+urllib.parse.urlencode(args) if args else ''
                rq=urllib.request.Request(url+path+qs,headers=headers)
                try:
                    with opener.open(rq,timeout=20) as res:return res.status,{k.lower():v for k,v in res.headers.items()},res.read(600000).decode()
                except urllib.error.HTTPError as ex:return ex.code,{k.lower():v for k,v in ex.headers.items()},ex.read(4096).decode()
            def projection(repo,mode,q='',**extras):
                status,hdr,raw=get(args=dict(repo=repo,mode=mode,format='json',q=q,**extras))
                if status!=200:raise ValueError('typed portal projection unavailable: '+mode+' '+str(status))
                ck(repo+': '+mode+' '+q+' '+','.join(sorted(extras))+' secure JSON headers',hdr.get('content-type','').startswith('application/json') and hdr.get('cache-control')=='no-store' and hdr.get('x-content-type-options')=='nosniff')
                return json.loads(raw)
            for repo,retained in [('saved',True),('metadata',False)]:
                graph=projection(repo,'graph','dispatchItem')
                ck(repo+' CLI graph matches real HTTP snapshot',cmd(repo,'symbol-uses','dispatchItem','--graph')==graph and graph['repo']==repo and graph['revision']==graph['revisions'][repo])
                grouped={g['root']['filePath']:g for g in graph['groups']}
                ck(repo+' exact duplicate targets remain separate',set(grouped)=={'first.ts','deps/second.ts'} and graph['multipleDefinitions'] and not graph['truncated'])
                ref=grouped['first.ts'];other_root=grouped['deps/second.ts']
                def groups(g):return {r['source']['name']:r for r in g['incoming'] if r['kind']=='calls'}
                a=groups(ref);b=groups(other_root)
                ck(repo+' same caller two actual sites, recursion retained',a['firstCaller']['count']==2 and {s['line'] for s in a['firstCaller']['sites']}=={4,5} and ref['recordedSelfCallSitePresent'] and a['dispatchItem']['count']==1)
                ck(repo+' homonym resolution belongs to correct definition',b['secondCaller']['count']==1 and 'firstCaller' not in b and 'secondCaller' not in a and not other_root['recordedSelfCallSitePresent'] and 'foreignMarker' not in json.dumps(graph))
                ident=ref['root']['id'];rev=graph['revision']
                exp=projection(repo,'expand',ident,revision=rev);ck(repo+' exact revision bound node ID expansion',exp['groups']==[ref] and cmd(repo,'symbol-uses',ident,'--expand','--at-revision',rev)==exp)
                for label,bad in [('missing pin',{}),('wrong pin',{'revision':'no'}),('id not name',{'revision':rev,'q':'dispatchItem'})]:
                    args=dict(repo=repo,mode='expand',format='json',q=ident);args.update(bad);ck(repo+' '+label,get(args=args)[0]==400)
                with session([cli,'--db',db,'--repo',repo,'serve','--mcp','--tools','callers,node,search'],env,tmp,tmp/'stdio.log') as (client,tools,_):
                    calls=json.loads(client.tool('callers',{'symbol':'dispatchItem','file':'first.ts'}));ns={n['id']:n['name'] for n in calls['nodes']}
                    ck(repo+' independently materialized firstCaller via MCP',any(e['to']['id']==ident and e['kind']=='calls' and ns.get(e['from']['id'])=='firstCaller' for e in calls['edges']))
                    ck(repo+' no new default MCP grant from portal',set(tools)=={'spannercg_callers','spannercg_node','spannercg_search'})
                process_receipt(processes,client.p.pid,'mcp',client.p.returncode)
                typ=projection(repo,'graph','Payload');ck(repo+' type root not promoted to callable',typ['groups'][0]['root']['kind']=='interface' and any(g['kind']=='references' and g['source']['name']=='consume' and any(site['line']==2 for site in g['sites']) for g in typ['groups'][0]['incoming']) and not any(g['kind']=='calls' for r in typ['groups'] for g in r['incoming']))
                sug=projection(repo,'suggest','dispatchI');ck(repo+' actual same-name prefix metadata',sug==cmd(repo,'symbol-uses','dispatchI','--suggest') and any(v['name']=='dispatchItem' and v['count']==2 for v in sug['items']))
                view=projection(repo,'viewer','dispatchItem',file='first.ts');ck(repo+' viewer matches retained/no-retained source state',view==cmd(repo,'symbol-uses','dispatchItem','--file','first.ts') and (view['sourceState']=='stored' and view['matchLines']==[1,2] if retained else view['sourceState']=='notStored' and view['content'] is None))
                cfg=projection(repo,'viewer','token',file='application.yml');ck(repo+' protected source never disclosed',cfg['sourceState']=='withheld' and cfg['content'] is None and 'benignPortalValueMustStayPrivate' not in json.dumps(cfg))
                big=projection(repo,'viewer','tooBig',file='large.ts');ck(repo+' over-limit and absent retention distinct',big['sourceState']==('overLimit' if retained else 'notStored') and big['content'] is None)
                empty=projection(repo,'graph','nevermatchesanything');ck(repo+' missing declaration no fabricated result',empty['groups']==[] and not empty['multipleDefinitions'])
                crowded=projection(repo,'graph','bounded');ck(repo+' 40 callers partial after 24 sites',crowded['truncated'] and sum(g['count'] for r in crowded['groups'] for g in r['incoming'])<=24 and len(crowded['groups'])==1)
                roots=projection(repo,'graph','sameRoot');ck(repo+' distinct root cap honest',roots['multipleDefinitions'] and roots['truncated'] and len(roots['groups'])==8)
                hint=projection(repo,'hint');ck(repo+' scoped hint real name equals local helper',hint==cmd(repo,'symbol-uses','--hint') and hint['symbol'] not in (None,'foreignMarker'))
                witness[repo]={'graph':graph,'hint':hint,'wideGroups':len(crowded['groups'][0]['incoming']),'revision':rev}
            foreign=projection('other','graph','foreignMarker')
            foreign_id=foreign['groups'][0]['root']['id']
            ck('foreign exact id refused in saved repo',get(args={'mode':'expand','format':'json','q':foreign_id,'repo':'saved','revision':witness['saved']['revision']})[0]==400)
            for label,request,headers,want in [
                ('no dashboard auth',{'mode':'graph','format':'json','q':'dispatchItem','repo':'saved'},{},401),
                ('wrong token',{'mode':'graph','format':'json','q':'dispatchItem','repo':'saved'},{'Authorization':'Bearer wrong'},401),
                ('invalid origin',{'mode':'graph','format':'json','q':'dispatchItem','repo':'saved'},{**auth,'Origin':'https://example.invalid'},403),
                ('missing repo',{'mode':'graph','format':'json','q':'dispatchItem'},auth,400),
                ('bad repo',{'mode':'graph','format':'json','q':'dispatchItem','repo':'not-present'},auth,400),
                ('empty query',{'mode':'graph','format':'json','q':'','repo':'saved'},auth,400),
                ('arbitrary path',{'mode':'viewer','format':'json','q':'x','repo':'saved','file':'../foreign/foreign.ts'},auth,400),
                ('bad file and mode',{'mode':'graph','format':'json','q':'dispatchItem','repo':'saved','file':'first.ts'},auth,400),
                ('offset not accepted in graph',{'mode':'graph','format':'json','q':'dispatchItem','repo':'saved','offset':1},auth,400),
                ('not explicit JSON',{'mode':'graph','q':'dispatchItem','repo':'saved'},auth,400),
                ('unknown field denied',{'mode':'suggest','format':'json','q':'disp','repo':'saved','db':'other.db'},auth,400)]:
                code,_,body=get(args=request,headers=headers);ck(label,code==want and 'foreignMarker' not in body and 'benignPortalValue' not in body)
            # Send duplicate credential headers using a genuine local HTTP connection.
            server=urllib.parse.urlsplit(url)
            dup=http.client.HTTPConnection(server.hostname,server.port,timeout=10)
            try:
                dup.putrequest('GET','/dashboard?mode=graph&format=json&repo=saved&q=dispatchItem')
                dup.putheader('Authorization',auth['Authorization']);dup.putheader('Authorization',auth['Authorization']);dup.endheaders()
                response=dup.getresponse();ck('duplicate dashboard credential rejected',response.status==401);response.read()
            finally:dup.close()
            ck('duplicate query key denied',get('/dashboard?mode=graph&format=json&repo=saved&q=dispatchItem&q=other')[0]==400)
            ck('unknown HTTP route remains unserved',get('/not-a-route')[0]==404)
            ck('old HTML dashboard still local read-only page','Codeweave' in get()[2])
            # A stale checkout and a republished revision are different situations.
            f=root/'first.ts';f.write_text(f.read_text().replace('dispatchItem','retiredName'))
            v=projection('saved','viewer','dispatchItem',file='first.ts',revision=witness['saved']['revision'])
            ck('dirty checkout does not replace retained body',v['sourceState']=='stored' and v['matchLines']==[1,2] and 'retiredName' not in v['content'])
            cmd('saved','sync',root,'--store-source')
            ck('stale page pin rejected after real sync',get(args={'mode':'graph','format':'json','repo':'saved','q':'dispatchItem','revision':witness['saved']['revision']})[0]==400)
            fresh=projection('saved','graph','dispatchItem',revision=cmd('saved','status')['revision'])
            ck('after sync removed name not grouped with surviving definition',[r['root']['filePath'] for r in fresh['groups']]==['deps/second.ts'])
        finally:
            stop_http(process)
            process_receipt(processes,process.pid,'http',process.returncode)
        final_hashes=fixture_inventory(root)
        if fixture_inventory(other)!=foreign_hashes:raise ValueError('foreign fixture changed')
    if harness!={str(p.relative_to(HERE.parent)):sha(p) for p in (Path(__file__),HERE.parent/'quality/public_mcp.py')}:
        raise ValueError('portal harness changed')
    ck('binary unchanged',sha(cli)==subject)
    doc=dict(binary_sha256=subject,harness_sha256=harness,fixture_sha256=hashes,fixture_sha256_after=final_hashes,foreign_fixture_sha256=foreign_hashes,processes=processes,checks=checks,witness=witness,scope='Actual same-archive scoped CLI, HTTP and MCP navigation observations. Not fake collector API or upstream GUI parity.')
    out.write_text(json.dumps(doc,indent=2)+'\n');print(f'{sum(checks.values())}/{len(checks)}',[k for k,v in checks.items() if not v]);return all(checks.values())
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);[p.add_argument(k,type=Path) for k in ('binary','out')];a=p.parse_args();raise SystemExit(0 if run(a.binary.resolve(),a.out.resolve()) else 1)
