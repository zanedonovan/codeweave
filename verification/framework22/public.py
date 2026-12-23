"""Old DB → current sync vs independent fresh, public CLI and persisted edge witnesses."""
import hashlib,json,os,sqlite3,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
F=H.parents[1]/'crates/indexer/tests/fixtures'
def sha(p):
    with open(p,'rb')as a:return hashlib.file_digest(a,'sha256').hexdigest()
def measure(old,new,stage):
    long='a'*900;short='uniqueExpoHapticCall';rn='mobile/';web='web/src/routes/'
    files={'web/package.json':'{"devDependencies":{"@sveltejs/kit":"2.20.8"}}','web/svelte.config.js':'export default {}'}
    for dest in ('login','register'):
        files[web+dest+'/+page.svelte']='<script>'+('export let data;'if dest=='login'else'let { data } = $props();')+'</script><h1>{data.title}</h1>'
        files[web+dest+'/+page.server.'+('js'if dest=='login'else'ts')]='export function load(){return {title:"demo"}}'
    # Independent package with identical route names/data but no Kit dependency.
    files.update({k.replace('web/','unrelated/',1):('{"private":true}'if k=='web/package.json'else v) for k,v in list(files.items())})
    for f in ('package.json','BatteryPackage.java','App.ts'):files[rn+f]=(F/'rn_events'/f).read_text()
    files[rn+'BatteryModule.java']=(H/'sdk/BatteryModule.java').read_text()
    for k,v in json.loads((F/'native_mobile/expo-ios.json').read_text()).items():
        if k.endswith('.swift'):
            line=next(l for l in v.splitlines()if short in l);v=v.replace(line,line+'\n'+line.replace(short,long))
        if k.endswith('.ts'):
            v+=f"\nexport async function impactLong() {{ return Haptics.{long}(); }}\n"
        files['expo/'+k]=v
    with tempfile.TemporaryDirectory()as d:
        h=Path(d);src=h/'repo';warm=h/'warm.db';fresh=h/'fresh.db'
        def put(k,v):
            path=src/k;path.parent.mkdir(parents=True,exist_ok=True);path.write_text(v)
        for k,v in files.items():put(k,v)
        def cmd(exe,db,*args):
            env=dict(os.environ)
            if exe==old:env['LLVM_PROFILE_FILE']='/dev/null'
            return json.loads(subprocess.check_output([exe,'--repo','r','--json','--db',db,*args],env=env,timeout=60))
        def facts(exe,db):
            events=[];pages=[];ids={};calls={}
            with sqlite3.connect(f'{db.as_uri()}?mode=ro',uri=True)as cx:
                rows={i:(n,p) for i,n,p in cx.execute("select id,name,path from node where repo='r'")}
                for (raw,) in cx.execute("select x.value from file f,json_each(f.data,'$.edges') x where f.repo='r'"):
                    e=json.loads(raw);m=e.get('metadata') or {};tag=m.get('synthesizedBy')
                    if tag not in ('rn-possible-global-event','sveltekit-page-data','mobile-native-call'):continue
                    a=e['source'];b=e['target'];an,ap=rows[a];bn,bp=rows[b]
                    if tag=='sveltekit-page-data':
                        assert e['kind']=='references' and bn=='load' and not m['runtimeVerified'] and ap.startswith('web/') and bp==m['targetFile']
                        target=cmd(exe,db,'node','load','--file',bp);assert not target['ambiguous'] and [x['id']for x in target['nodes']]==[b]
                        pages.append((ap,bp,e['line'],e['column'],m['targetLine'],m['targetColumn']))
                    elif tag=='rn-possible-global-event':
                        assert e['kind']=='possible_event_callback' and an=='report' and bn=='onBattery' and m['event']=='batteryTick' and m['bus']=='global-RCTDeviceEventEmitter' and not m['deliveryVerified']
                        assert m['helperEmitAt']['file']==ap and m['subscriptionAt']['file']==bp
                        events.append((ap,bp,m['event'],m['helperEmitAt']['line'],m['subscriptionAt']['line']))
                    elif an in ('impactAsync','impactLong'):
                        assert e['kind']=='calls' and bp=='expo/ios/HapticsModule.swift'
                        target=cmd(exe,db,'node',an,'--file',ap);[node]=target['nodes'];assert any(x['kind']=='calls' and x['from']['id']==a and x['to']['id']==b for x in node['callees']['edges'])
                        ids[an]=b;calls[an]=(ap,bp,bn)
            assert set(ids)=={'impactAsync','impactLong'}
            return dict(pages=sorted(pages),events=sorted(events),ids=ids,calls=calls)
        a=cmd(old,warm,'index',src);before=facts(old,warm)
        assert before['pages']==[] and before['events']==[] and len(before['ids']['impactLong'].encode())>384
        b=cmd(new,warm,'sync',src);up=facts(new,warm);c=cmd(new,fresh,'index',src);after=facts(new,fresh)
        yes=[(web+f+'/+page.svelte',web+f+'/+page.server.'+ext)for f,ext in [('login','js'),('register','ts')]]
        assert [x[:2]for x in after['pages']]==yes,after['pages']
        assert after['events']==[(rn+'BatteryModule.java',rn+'App.ts','batteryTick',14,5)],after['events']
        assert before['ids']['impactAsync']==after['ids']['impactAsync'] and before['calls']==after['calls']
        assert len(after['ids']['impactLong'].encode())<64 and after['ids']['impactLong']!=after['ids']['impactAsync']
        if not stage:
            assert b['published'] and a['revision']!=b['revision'] and b['revision']==c['revision'] and up==after
            assert not any(b['sourceChanges'].get(k)for k in('added','modified','removed'))
        no=cmd(new,fresh,'sync',src);assert not no['published'] and no['extracted']==0
        controls={}
        def check(label,page_count,event_count):
            cmd(new,fresh,'sync',src);v=facts(new,fresh);ind=h/(label+'.db');cmd(new,ind,'index',src);assert v==facts(new,ind)
            assert (len(v['pages']),len(v['events']))==(page_count,event_count),(label,v)
            controls[label]={'routes':[x[0]for x in v['pages']],'events':v['events'],'short_id':v['ids']['impactAsync'],'long_id':v['ids']['impactLong']}
            return v
        put('web/svelte.config.js',"export default {kit:{files:{routes:'custom'}}}");check('override',0,1)
        put('web/svelte.config.js',files['web/svelte.config.js']);put(web+'login/+page@group.svelte','<h1>other</h1>');check('competing-page',1,1)
        (src/(web+'login/+page@group.svelte')).unlink();(src/(web+'register/+page.server.ts')).unlink();check('delete-sibling',1,1)
        put(web+'register/+page.server.ts',files[web+'register/+page.server.ts'])
        prov=rn+'BatteryPackage.java';put(prov,files[prov].replace('new BatteryModule(ctx)','new Another(ctx)'));check('no-provider',2,0)
        put(prov,files[prov]);put('mobile/package.json',files['mobile/package.json'].replace('0.74.0','^0.74.0'));check('unknown-runtime-version',2,0)
        put('mobile/package.json',files['mobile/package.json'])
        for k in ('expo/ios/HapticsModule.swift','expo/src/index.ts'):put(k,files[k].replace(long,long[:-1]+'b'))
        ret=check('retarget-long',2,1);assert ret['ids']['impactLong']!=after['ids']['impactLong'] and ret['ids']['impactAsync']==after['ids']['impactAsync']
        return dict(previous_sha256=sha(old),candidate_sha256=sha(new),driver_sha256=sha(__file__),fixture_sha256={k:hashlib.sha256(v.encode()).hexdigest()for k,v in files.items()},stage=stage,epochs=[{k:x[k]for k in('revision','extracted','reused','published')}for x in (a,b,c,no)],previous=before,upgraded=up,fresh=after,controls=controls,scope='Actual persistent source graph and public CLI node/callee observations. No deployed routes or Android event delivery.')
if __name__=='__main__':
    old,new,out=map(lambda x:Path(x).resolve(),sys.argv[1:4]);v=measure(old,new,'--stage'in sys.argv[4:]);out.write_text(json.dumps(v,indent=2)+'\n');print(v['epochs'],list(v['controls']))
