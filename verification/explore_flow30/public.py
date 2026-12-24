"""Real current CLI and rmcp, authentic TypeScript execution, exact migration/retention."""
import argparse
import hashlib
import json
import os
import select
import sqlite3
import subprocess
import tempfile
from pathlib import Path
from baseline import FILES, sha


def measure(prior,cli,tsc,stage=False):
    checks=[]
    def check(label,condition):
        if not condition: raise AssertionError(label)
        checks.append(label)
    env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_','GOOGLE_','CLOUDSDK_','GIT_'))};env.update(DO_NOT_TRACK='1',GIT_CONFIG_GLOBAL='/dev/null',SPANNERCG_NO_DAEMON='1',SPANNERCG_TELEMETRY='0')
    with tempfile.TemporaryDirectory() as work:
        w=Path(work); project=w/'project'; project.mkdir(); build=w/'js'; home=w/'home';home.mkdir();env.update(HOME=str(home),XDG_CONFIG_HOME=str(home/'config'),XDG_CACHE_HOME=str(home/'cache'))
        for p,s in FILES.items():(project/p).write_text(s)
        (project/'other.ts').write_text(FILES['bus.ts']); (project/'other-billing.ts').write_text(FILES['billing.ts'].replace("'./bus'","'./other'"))
        subprocess.run(['node',tsc,'--strict','--target','ES2022','--module','commonjs','--outDir',build,*FILES,'other.ts','other-billing.ts'],cwd=project,env=env,check=True,capture_output=True,timeout=45)
        def actual_cov(name,code,module):
            target=w/name;target.mkdir();e=dict(env,NODE_V8_COVERAGE=str(target));subprocess.run(['node','-e',code],cwd=build,env=e,check=True,capture_output=True,timeout=30)
            artifacts=list(target.glob('*.json'));assert artifacts
            scripts=[script for artifact in artifacts for script in json.loads(artifact.read_text())['result']]
            calls=[fn['ranges'][0]['count'] for script in scripts if script['url'].endswith('/checkout.js') for fn in script['functions'] if fn['functionName']=='completeCheckout'];assert calls==[1]
            loaded=[script for script in scripts if script['url'].endswith('/'+module+'.js')]
            counts=[fn['ranges'][0]['count'] for script in loaded for fn in script['functions'] if fn['functionName']=='settleInvoice']
            if name=='unloaded':assert not loaded;return 0
            assert len(counts)==1
            return counts[0]
        check('exact original registered module actual callback',actual_cov('loaded',"require('./billing');require('./checkout').completeCheckout(1)",'billing')==1)
        check('exact original registration module not loaded',actual_cov('unloaded',"require('./checkout').completeCheckout(1)",'billing')==0)
        check('runtime same literal other singleton zero callback',actual_cov('other',"require('./other-billing');require('./checkout').completeCheckout(1)",'other-billing')==0)
        # Authored runtime-isolation files do not become part of the indexed fixture.
        for p in ('other.ts','other-billing.ts'):(project/p).unlink()
        db=w/'graph.db'
        def invoke(exe,*args,database=db,markdown=False):
            e=dict(env)
            if exe==prior:e['LLVM_PROFILE_FILE']='/dev/null'
            res=subprocess.run([exe,'--repo','r','--db',database,*args],cwd=w,env=e,check=True,capture_output=True,text=True,timeout=40)
            return res.stdout if markdown else json.loads(res.stdout)
        if stage:invoke(cli,'index',project,'--store-source')
        else:
            invoke(prior,'index',project,'--store-source')
            old=invoke(prior,'explore','stepOne stepThree');check('old flow gap','staticFlow' not in old)
            check('actual old archive migration publishes',invoke(cli,'sync',project,'--store-source')['published'] is True)
            check('unchanged current revision sync no-op',invoke(cli,'sync',project,'--store-source')['published'] is False)
        def snapshot(database=db):
            with sqlite3.connect(f'file:{database}?mode=ro',uri=True)as c:
                return {name:c.execute(f'SELECT * FROM {name} ORDER BY '+cols).fetchall()for name,cols in [('edge','1,2,3,4,5,6,7'),('direct_call_site','1,2,3,4,5'),('event_bus_site','1,2,3,4,5')]}
        before=snapshot();flow=invoke(cli,'explore','stepOne stepThree');rev=invoke(cli,'explore','stepThree stepOne')
        check('two source call sites exact path',len(flow['staticFlow']['sites'])==2 and flow['staticFlow']['runtimeVerified'] is False)
        check('query order not runtime direction',flow['staticFlow']==rev['staticFlow'])
        fm=invoke(cli,'explore','--markdown','stepOne stepThree',markdown=True);check('explicit Markdown exact static heading','**Flow**' in fm and 'not runtime order' in fm)
        ev=invoke(cli,'explore','completeCheckout settleInvoice');r=ev['eventDispatch'];check('literal callback metadata possible-only',r['registrationExecutionVerified'] is False and len(r['sites'])==1 and r['sites'][0]['eventKey']=='invoice.settled' and r['sites'][0]['registration']['filePath']=='billing.ts')
        em=invoke(cli,'explore','--markdown','completeCheckout settleInvoice',markdown=True);check('explicit Markdown possible dispatch','**Dynamic-dispatch links among your symbols**' in em and 'registration execution unverified' in em)
        def mcp(query):
            proc=subprocess.Popen([cli,'--db',db,'--repo','r','serve','--response-format','markdown'],cwd=w,env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,bufsize=1)
            def send(obj):proc.stdin.write(json.dumps(obj)+'\n');proc.stdin.flush()
            def receive(ident):
                for _ in range(10):
                    if not select.select([proc.stdout],[],[],10)[0]:raise TimeoutError('MCP response')
                    msg=json.loads(proc.stdout.readline())
                    if msg.get('id')==ident:return msg
                raise AssertionError('missing MCP id')
            try:
                send({'jsonrpc':'2.0','id':1,'method':'initialize','params':{'protocolVersion':'2025-03-26','capabilities':{},'clientInfo':{'name':'source-evidence-test','version':'1'}}});assert 'result' in receive(1)
                send({'jsonrpc':'2.0','method':'notifications/initialized'})
                send({'jsonrpc':'2.0','id':2,'method':'tools/list','params':{}});names=[t['name'] for t in receive(2)['result']['tools']];tool=next(n for n in names if n=='explore' or n.endswith('_explore'))
                send({'jsonrpc':'2.0','id':3,'method':'tools/call','params':{'name':tool,'arguments':{'query':query}}});r=receive(3)['result'];assert not r.get('isError');return '\n'.join(c['text'] for c in r['content'] if c.get('type')=='text')
            finally:
                proc.stdin.close()
                try:
                    rc=proc.wait(timeout=5)
                    if rc!=0:raise RuntimeError('MCP child did not exit cleanly')
                except subprocess.TimeoutExpired:
                    proc.terminate();proc.wait(timeout=5);raise RuntimeError('MCP child did not drain')
        check('actual rmcp explicit Markdown flow','**Flow**' in mcp('stepOne stepThree'))
        check('actual rmcp explicit Markdown event','registration execution unverified' in mcp('completeCheckout settleInvoice'))
        check('read operations preserve persisted site graph',snapshot()==before)
        invoke(cli,'sync',project,'--no-store-source');ev=invoke(cli,'explore','completeCheckout settleInvoice');check('source revocation literal omitted','eventKey' not in ev['eventDispatch']['sites'][0]);withheld=snapshot()['event_bus_site'];check('source-free supplemental literal not retained',len(withheld)==1 and withheld[0][-2] is None)
        (project/'billing.ts').write_text(FILES['billing.ts'].replace("bus.on('invoice.settled', settleInvoice);",''));invoke(cli,'sync',project,'--no-store-source');check('actual removal retracts event','eventDispatch' not in invoke(cli,'explore','completeCheckout settleInvoice'))
        fresh=w/'fresh.db';invoke(cli,'index',project,'--no-store-source',database=fresh);check('actual warm/fresh exact graph after removal',snapshot()==snapshot(fresh))
    return {'prior_cli_sha256':sha(prior),'cli_sha256':sha(cli),'runner_sha256':sha(__file__),'baseline_helper_sha256':sha(Path(__file__).with_name('baseline.py')),'source_sha256':{k:hashlib.sha256(v.encode()).hexdigest() for k,v in FILES.items()},'tsc_sha256':sha(tsc),'typescript_version':subprocess.check_output(['node',tsc,'--version'],text=True).strip(),'stage_same_epoch':stage,'actual_checks':checks,'scope':'Actual local TypeScript/Node V8 and current CLI/rmcp explicit presentation; no original raw-default credit inferred.'}

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('prior',type=Path);p.add_argument('cli',type=Path);p.add_argument('tsc',type=Path);p.add_argument('out',type=Path);p.add_argument('--stage',action='store_true');a=p.parse_args();d=measure(a.prior.resolve(),a.cli.resolve(),a.tsc.resolve(),a.stage);a.out.write_text(json.dumps(d,indent=2)+'\n');print(len(d['actual_checks']),flush=True)
