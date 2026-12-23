"""Real CLI and official rmcp client→HTTP server responses, scoped archives and checked-out decoys."""
import argparse, collections, hashlib, json, os, re, secrets, select, subprocess, sys, tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent/'mcp_scope'))
from ordered import exchange
def digest(p):
    with open(p,'rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
DECL=set('module class struct interface trait protocol function method constructor property field variable constant enum enum_member type_alias namespace parameter component'.split())
def counts(v):
    nodes=v['nodes'];files={(n['repo'],n['filePath']) for n in nodes};per=collections.Counter()
    for n in nodes:
        body=n.get('code',{}).get('text','')
        if body:per[(n['repo'],n['filePath'])]+=len(body.encode())
    return dict(nodes=len(nodes),declarations=sum(n['kind'] in DECL for n in nodes),files=len(files),filesWithSource=len(per)),per
def command(cli,db,repo,env,root,*args):
    return json.loads(subprocess.check_output([cli,'--db',db,'--repo',repo,'--json',*args],cwd=root,env=env,stderr=subprocess.PIPE,timeout=100))
def run(cli,path,previous=None,adaptive=None):
    sh=digest(cli);old=digest(previous) if previous else None;checks={};observations={}
    def check(label,ok):
        if label in checks:raise ValueError('duplicate check: '+label)
        checks[label]=bool(ok)
    with tempfile.TemporaryDirectory() as w:
        t=Path(w).resolve();home=t/'isolated-home';home.mkdir()
        env={k:v for k,v in os.environ.items() if not k.startswith(('CODEWEAVE_','SPANNERCG_'))}
        env.update(HOME=str(home),XDG_CACHE_HOME=str(home/'cache'),XDG_CONFIG_HOME=str(home/'config'))
        env.setdefault('LLVM_PROFILE_FILE',str(t/'test-%m-%p.profraw'))
        db=t/'facts.db';src=t/'tier-sources';src.mkdir(); large=t/'foreign';large.mkdir(); marker='FictionalPrivateValueForAcceptance'
        # Three genuinely different rows of overlapping source: class, method and child; many
        # nearby methods permit a stricter file ceiling to kick in before the global limit.
        body='雪🎈\\\\"'*55
        (src/'cluster.ts').write_text('export class Cluster {\n'+''.join('  clusterMethod'+str(i)+'() { return '+json.dumps(body+str(i),ensure_ascii=False)+'; }\n' for i in range(34))+'}\n')
        (src/'flow.ts').write_text("export function publish_status() { return build_status(); }\nexport function build_status() { return send_status(); }\nexport function send_status() { return 'ok'; }\n")
        for i in range(8):(src/f'status_widget_{i}.ts').write_text(f'export function status_widget_{i}() {{ return {i}; }}\n')
        (src/'application.yml').write_text('receipts:\n  token: '+marker+'\n')
        def fill(directory,n):
            old=len(list(directory.iterdir()))
            for i in range(old,n):(directory/f'file_{i:04}.ts').write_text(f'export const neutral_{i}=0;\n')
        fill(large,500);fill(src,149)
        def cmd(repo,*args):return command(cli,db,repo,env,t,*args)
        cmd('far','index',large)
        token=t/'token';token.write_text(secrets.token_urlsafe(34));token.chmod(0o600)
        server=subprocess.Popen([cli,'--db',db,'http','--listen','127.0.0.1:0','--token-file',token],cwd=t,env=env,stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,text=True)
        try:
            if not select.select([server.stderr],[],[],25)[0]:raise TimeoutError('no HTTP listener')
            url=re.search(r'(http://127\.0\.0\.1:[0-9]+/mcp)',server.stderr.readline())[1]
            def both(repo,query,label,maxfiles=None):
                frames=[dict(id=1,method='initialize',params={'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'curation','version':'1'}}),dict(method='notifications/initialized',params={}),dict(id=2,method='tools/list',params={}),dict(id=3,method='tools/call',params={'name':'spannercg_explore','arguments':{'repo':repo,'query':query,**({'maxFiles':maxfiles} if maxfiles else {})}})]
                rs=exchange([cli,'connect','--url',url,'--token-file',token],frames,env=env,cwd=t)
                hello,catalog,reply=[x['result'] for x in rs];text=reply['content'][0]['text'];v=json.loads(text)
                cv=cmd(repo,'explore',query,*(['--max-files',str(maxfiles)] if maxfiles else []))
                check(label+' CLI and rmcp bridge return same held snapshot',v==cv and v['repo']==repo and v['revision']==v['revisions'][repo] and set(v['revisions'])=={repo})
                check(label+' no grants or raw protected value',not reply.get('isError') and hello['protocolVersion']=='2025-11-25' and [r['name'] for r in catalog['tools']]==['spannercg_explore'] and marker not in text)
                c,bs=counts(v);check(label+' final counts and actual numbered UTF8 bytes',v.get('counts')==c and sum(bs.values())==v['sourceBytes'])
                check(label+' compact cap',len(text.encode())<=v['outputByteBudget'])
                return v,c,bs
            for n,cap,total in [(149,4800,19500),(150,6400,25000),(499,6400,25000),(500,8000,25000)]:
                fill(src,n);op='index' if n==149 else 'sync';cmd('local',op,src,'--store-source')
                status=cmd('local','status')
                v,c,bs=both('local','Cluster',str(n))
                check(str(n)+' published exact file count',status['counts']['files']==n)
                check(str(n)+' scoped tier, not foreign 500 files',v.get('fileSourceByteBudget')==cap and v['outputByteBudget']==total)
                byte_count=bs[('local','cluster.ts')]
                check(str(n)+' one file cannot consume global allowance',0<byte_count<=cap and c['declarations']>=2 and any(x['name']=='Cluster' and x['kind']=='class' for x in v['nodes']) and any(x['kind']=='method' and x['name'].startswith('clusterMethod') for x in v['nodes']) and v['truncated'])
                observations[str(n)]={'revision':v['revision'],'actual':c,'sourceBytes':v['sourceBytes'],'sourceFromCluster':byte_count,'fileBudget':v.get('fileSourceByteBudget'),'totalBudget':v['outputByteBudget']}
            # Actual public flow and disconnected spelling-only files (not evidence of calls).
            flow,c,bs=both('local','publish status','flow')
            edges=flow['edges'];lookup={n['id']:n['name'] for n in flow['nodes']}
            check('materialized flow with unrelated decoys not on call spine',('local','flow.ts') in bs and any(lookup[e['from']['id']]=='publish_status' and lookup[e['to']['id']]=='build_status' and e['kind']=='calls' for e in edges) and not any('widget_' in lookup[e[k]['id']] for e in edges if e['kind']=='calls' for k in ('from','to')))
            check('curated counts exclude gathered-but-absent files',c['files']<=8 and len(list(src.glob('status_widget_*.ts')))==8)
            protected,pc,_=both('local','receipts.token token','configuration')
            check('protected keys metadata remains, no body counted',pc['nodes']>0 and pc['filesWithSource']==0 and any(x.get('code',{}).get('withheld') for x in protected['nodes']))
            none,nc,_=both('local','qwertynoresultsatall','no results')
            check('empty result has zero counts',nc=={'nodes':0,'declarations':0,'files':0,'filesWithSource':0})
            tiny=t/'thunks';tiny.mkdir();(tiny/'package.json').write_text('{"name":"app","dependencies":{"@reduxjs/toolkit":"^2"}}')
            thunk="""import { createAsyncThunk } from '@reduxjs/toolkit';
export const innerThunk = createAsyncThunk('app/inner', async (n: number) => n * 2);
export const outerThunk = createAsyncThunk('app/outer', async (n: number, { dispatch }) => {
  await dispatch(innerThunk(n));
});
export function normalHelper(n:number){ return n; }
export function normalCaller(n:number){ return normalHelper(n); }
"""
            f=tiny/'thunks.ts';f.write_text(thunk);(tiny/'shadow.ts').write_text("export const innerThunk = () => 'decoy';\n")
            def dispatch(v):
                ns={n['id']:n for n in v['nodes']}
                return [e for e in v['edges'] if ns[e['from']['id']]['name']=='outerThunk' and ns[e['to']['id']]['name']=='innerThunk']
            for repo,retain in [('saved',True),('without',False)]:
                f.write_text(thunk);cmd(repo,'index',tiny,*(['--store-source'] if retain else []))
                f.write_text(thunk.replace('n * 2','"NotInIndexedSnapshot"')) # no public read from dirty checkout
                out,c,bs=both(repo,'outerThunk innerThunk',repo)
                ns={n['id']:n for n in out['nodes']};ds=dispatch(out);typed=[e for e in ds if e.get('semantics')=='redux-thunk-dispatch']
                check(repo+' counts vs retention',bool(bs)==retain and 'NotInIndexedSnapshot' not in json.dumps(out))
                check(repo+' source-grounded typed dispatch, not the decoy',len(typed)==1 and typed[0]['kind']=='calls' and typed[0]['provenance']=='heuristic' and typed[0]['line']==4 and typed[0]['column']>=0 and all(ns[typed[0][k]['id']]['kind']=='constant' and ns[typed[0][k]['id']]['filePath']=='thunks.ts' for k in ('from','to')) and all(ns[e['to']['id']]['filePath']=='thunks.ts' for e in ds))
                direct,_,_=both(repo,'normalCaller normalHelper',repo+' direct');check(repo+' direct call not mislabelled',any(e['kind']=='calls' and not e.get('semantics') for e in direct['edges']) and not any(e.get('semantics')=='redux-thunk-dispatch' for e in direct['edges']))
            f.write_text(thunk.replace("'@reduxjs/toolkit'", "'./other-factory'"));cmd('saved','sync',tiny,'--store-source')
            replaced,_,_=both('saved','outerThunk innerThunk','same sites different provider')
            check('identical site and spelling without Redux source no longer qualified',not any(e.get('semantics')=='redux-thunk-dispatch' for e in dispatch(replaced)))
            f.write_text(thunk.replace('await dispatch(innerThunk(n));','await Promise.resolve(n);'));cmd('saved','sync',tiny,'--store-source')
            changed,_,_=both('saved','outerThunk innerThunk','removed site')
            check('removed dispatch retracts both endpoints relation',not dispatch(changed))
            if adaptive:
                pinned=HERE.parent/'ranked_context/original-observed.json'
                wanted={k:v for k,v in json.loads(pinned.read_text())['fixture_sha256'].items() if k.startswith('adaptive/')}
                observed={'adaptive/'+str(p.relative_to(adaptive)):digest(p) for p in adaptive.rglob('*') if p.is_file()}
                if observed!=wanted or len(wanted)!=10:raise ValueError('adaptive source fixture differs from ten pinned real inputs')
                q='dispatch proceed handleLogging LoggingInterceptor BridgeInterceptor CacheInterceptor RetryInterceptor ResponseFormatter'
                cmd('adaptive','index',adaptive,'--store-source')
                projected,c,bs=both('adaptive',q,'adaptive projection',12)
                unadapted=command(cli,db,'adaptive',{**env,'SPANNERCG_ADAPTIVE_EXPLORE':'0'},t,'explore',q,'--max-files','12')
                uc,ub=counts(unadapted)
                check('actual adaptive skeleton reduces counted source files',projected.get('adaptiveSpineSites') and c['filesWithSource']<uc['filesWithSource'] and sum(bs.values())<sum(ub.values()) and unadapted.get('counts')==uc)
                check('retained signature-only files stay visible but have no counted bodies', any(n.get('code',{}).get('presentation')=='signatures' and ('adaptive',n['filePath']) not in bs for n in projected['nodes']))
                observations['adaptive']={'filesWithSource':c['filesWithSource'],'disabledFilesWithSource':uc['filesWithSource'],'sourceBytes':sum(bs.values()),'disabledSourceBytes':sum(ub.values()),'fixture_sha256':wanted}
            if previous:
                legacy=t/'legacy.db';f.write_text(thunk)
                command(previous,legacy,'leg',{**env,'LLVM_PROFILE_FILE':'/dev/null'},t,'index',tiny)
                def legacy_query():return command(cli,legacy,'leg',env,t,'explore','outerThunk innerThunk')
                cold=dispatch(legacy_query());check('old read-only store never invents qualifier',bool(cold) and all(not e.get('semantics') for e in cold))
                # Opening writer alone is not re-publication. Add one benign source line
                # so the current CLI genuinely republishes even on the pre-epoch worktree.
                f.write_text(thunk+'// reindex control\n');command(cli,legacy,'leg',env,t,'sync',tiny)
                upgraded=dispatch(legacy_query());fresh=t/'new.db';command(cli,fresh,'leg',env,t,'index',tiny)
                check('warm sync equals independent fresh qualifiers',any(e.get('semantics')=='redux-thunk-dispatch' for e in upgraded) and upgraded==dispatch(command(cli,fresh,'leg',env,t,'explore','outerThunk innerThunk')))
        finally:server.terminate();server.wait(timeout=12)
    check('executables unchanged',digest(cli)==sh and (not previous or digest(previous)==old))
    doc=dict(binary_sha256=sh,previous_binary_sha256=old,harness_sha256={str(p.relative_to(HERE.parent)):digest(p) for p in (Path(__file__).resolve(),HERE.parent/'mcp_scope/ordered.py',HERE.parent/'ranked_context/original-observed.json')},checks=checks,tiers=observations,scope='Decoded compact UTF8 graph results, not wire bytes, tokens, Markdown parity, or a dynamic call execution. Paths are paired with repository IDs. No large tier sum across other publications.')
    path.write_text(json.dumps(doc,indent=2)+'\n');print(f'{sum(checks.values())}/{len(checks)}', [k for k,v in checks.items() if not v]);return all(checks.values())
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);p.add_argument('--previous',type=Path);p.add_argument('--adaptive',type=Path)
    a=p.parse_args();raise SystemExit(0 if run(a.binary.resolve(),a.out.resolve(),a.previous.resolve() if a.previous else None,a.adaptive.resolve() if a.adaptive else None) else 1)
