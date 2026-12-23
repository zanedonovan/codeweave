"""Explicit stdin hook, real isolated SQLite archive, public MCP metadata and historical contrast."""
import argparse,hashlib,importlib.util,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
CLIENT=HERE.parent/'quality/public_mcp.py'
sp=importlib.util.spec_from_file_location('client',CLIENT);client=importlib.util.module_from_spec(sp);sp.loader.exec_module(client)
def digest(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def run(cli,out,prior=None):
    sha=digest(cli);old=digest(prior) if prior else None;checks={};states={}
    def check(k,v):checks[k]=bool(v)
    with tempfile.TemporaryDirectory() as w:
        w=Path(w);db=w/'graph.db';root=w/'src';other=w/'other';root.mkdir();other.mkdir()
        (other/'decoy.ts').write_text('export class GitHub {}\nexport class ForeignOnly {}\n')
        odd='quote" and [bracket].ts'
        files={odd:'export class UserService {}\nexport class OrderStateMachine {}\nexport class CheckoutService {}\nexport class CheckoutController {}\nexport function loadHTTPConnection() {return "UNPUBLISHED_PROMPT_BODY_CANARY"}\nexport function TypoHelper(){}\nexport function TypoPlanner(){}\nexport function loneSingleton(){}\nexport function github(){}\n',
          'noise.ts':'\n'.join('export class DataLoaderX%d {}'%i for i in range(40))+'\n'+'\n'.join('export class RangeMember%d {}'%i for i in range(12)),
          'private.yaml':'privateConfig: ARTIFICIAL_VALUE_CANARY\n','README.md':'this is not a declaration\n', 'consumer.ts':"import { Thing } from 'external-unindexed-pkg';\nexport function consume(){return 1}\n"}
        for n,s in files.items():(root/n).write_text(s)
        fixtures={n:digest(root/n) for n in files};env=dict(os.environ);env.setdefault('LLVM_PROFILE_FILE',str(w/'%m-%p.profraw'))
        def cmd(exe,dbpath,repo=None):return [exe,'--db',dbpath,*(['--repo',repo] if repo else [])]
        def index(repo,p,mode,retain=False):return json.loads(subprocess.check_output([*cmd(cli,db,repo),'--json',mode,p,*(['--store-source'] if retain else [])],env=env))
        def hook(raw,repo='main',target=db,exe=cli):
            raw=raw if isinstance(raw,bytes) else json.dumps(raw,ensure_ascii=False).encode()
            x=subprocess.run([*cmd(exe,target,repo),'prompt-hook'],input=raw,cwd=other,env=env if exe==cli else dict(env,LLVM_PROFILE_FILE='/dev/null'),capture_output=True,timeout=10)
            if x.returncode!=0 or x.stderr:raise ValueError('hook should be silent on standard error')
            if not x.stdout:return None
            value=json.loads(x.stdout)['hookSpecificOutput'];assert value['hookEventName']=='UserPromptSubmit'
            msg=value['additionalContext'];assert msg.startswith('Local code graph candidates') and len(x.stdout)<10000
            assert not any(v in msg for v in ['UNPUBLISHED_PROMPT_BODY_CANARY','ARTIFICIAL_VALUE_CANARY','EPHEMERAL_USER_NOTE','DO_NOT_OPEN_CWD','DIRTY_CHECKOUT_MARKER'])
            return json.loads(msg.split('\n',1)[1])
        def event(prompt):return {'hook_event_name':'UserPromptSubmit','prompt':prompt,'cwd':str(other),'private_note':'EPHEMERAL_USER_NOTE'}
        check('missing archive never created',not hook(event('UserService'),target=w/'missing.db') and not (w/'missing.db').exists())
        index('other',other,'index',True);(other/'DO_NOT_OPEN_CWD').write_text('IGNORE')
        for mode,retain in [('default',False),('retained',True)]:
            pfx=mode+': '
            for n,s in files.items():(root/n).write_text(s)
            index('main',root,('sync' if retain else 'index'),retain)
            (root/odd).write_text('export class DirtyCheckoutMarker {} // DIRTY_CHECKOUT_MARKER')
            conn=sqlite3.connect('file:'+str(db)+'?mode=ro',uri=True)
            revision=conn.execute('select revision from repo where id=?',('main',)).fetchone()[0]
            before=(digest(db),db.stat().st_mtime_ns,conn.execute('pragma data_version').fetchone()[0])
            with subprocess.Popen([*cmd(cli,db,'main'),'serve','--mcp'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,bufsize=0,env=env) as process:
                ss=client.Session(process);ss.send('initialize',{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'scoped-hook','version':'1'}});ss.send('notifications/initialized',{},True)
                check(pfx+'default MCP surface unchanged',[t['name'] for t in ss.send('tools/list',{})['tools']]==['spannercg_explore'])
                def names(prompt):return {r['name'] for r in (hook(event(prompt)) or {}).get('matches',[])}
                for prompt,expected in [('как работает UserService?','UserService'),('这一段 UserService 的调用链','UserService'),('state machine','OrderStateMachine'),('checkout services','CheckoutService'),('checkout','CheckoutController'),('HTTP','loadHTTPConnection')]:
                    h=hook(event(prompt));rows=(h or {}).get('matches',[]);hit=next((x for x in rows if x['name']==expected),None)
                    check(pfx+prompt+' metadata only',bool(hit) and h['revision']==revision and hit['file']==odd and set(hit)=={'file','name','line','kind'})
                    graph=json.loads(ss.tool('explore',{'query':expected}));facts={(n['name'],n['filePath'],n['startLine'],n['kind']) for n in graph['nodes'] if n['repo']=='main'}
                    check(pfx+prompt+' same-revision API witness',bool(hit) and graph['revision']==revision and (hit['name'],hit['file'],hit['line'],hit['kind']) in facts)
                process.stdin.close();process.wait(timeout=12)
            for prompt in ['GitHub','I really love GitHub','where is GitHub?','исправь эту опечатку','修复这个拼写错误','machine','data','fix this typo','README.md','getUserService.md','external unindexed','privateConfig','DirtyCheckoutMarker','追踪','flower Connecticut calligraphy','state ' * 70,'\U0001f7e2'*20]:
                check(pfx+'no hint: '+prompt[:28],not names(prompt))
            results=hook(event(' '.join('RangeMember%d'%i for i in range(12))));check(pfx+'at most five actual unique',bool(results) and len(results['matches'])==len({r['name'] for r in results['matches']})==5)
            check(pfx+'sibling really contains brand','GitHub' in {x['name'] for x in hook(event('GitHub'),repo='other')['matches']})
            for k,raw,repo in [('explicit unknown',event('UserService'),'missing'),('no implicit multi repo',event('UserService'),None),('wrong hook',dict(event('UserService'),hook_event_name='PreToolUse'),'main'),('malformed',b'{','main'),('no prompt',{'cwd':str(other)},'main'),('oversized',b' '*65537,'main')]:
                check(pfx+k,hook(raw,repo) is None)
            h=event('UserService');raw=json.dumps(h).encode();check(pfx+'exact 64KiB accepted',hook(raw+b' '*(65536-len(raw))) is not None)
            after=(digest(db),db.stat().st_mtime_ns,conn.execute('pragma data_version').fetchone()[0]);check(pfx+'archive bytes and logical data_version unchanged',before==after);conn.close()
            states[mode]={'revision':revision,'fixture_sha256':fixtures}
            if prior:
                check(pfx+'prior emitted ungrounded singleton from same published archive',hook(event('machine'),exe=prior) is not None and not names('machine'))
        check('input binaries unchanged',sha==digest(cli) and (not prior or old==digest(prior)))
    out.write_text(json.dumps(dict(binary_sha256=sha,prior_sha256=old,client_sha256=digest(CLIENT),harness_sha256=digest(__file__),checks=checks,states=states,passed=all(checks.values())),ensure_ascii=False,indent=2)+'\n')
    print(sum(checks.values()),len(checks),[k for k,v in checks.items() if not v]);return all(checks.values())
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);p.add_argument('--prior',type=Path);a=p.parse_args();raise SystemExit(0 if run(a.binary.resolve(),a.out.resolve(),a.prior.resolve() if a.prior else None) else 1)
