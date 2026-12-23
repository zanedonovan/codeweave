"""Public published-graph test. Raw JSON ordering, real declarations and source dispositions."""
import argparse,hashlib,importlib.util,json,os,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
CLIENT=HERE.parent/'quality/public_mcp.py'
spec=importlib.util.spec_from_file_location('client',CLIENT);client=importlib.util.module_from_spec(spec);spec.loader.exec_module(client)
def digest(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def run(cli,out):
    tests={}; observed={};sha=digest(cli)
    def check(k,v):tests[k]=bool(v)
    with tempfile.TemporaryDirectory() as w:
        w=Path(w);db=w/'graph.sqlite';src=w/'local';src.mkdir();env=dict(os.environ);env.setdefault('LLVM_PROFILE_FILE',str(w/'%m-%p.profraw'))
        args=[cli,'--db',db,'--repo','local','--json']
        def command(ops,base=None,fail=False):
            r=subprocess.run([*(base or args),*ops],cwd=w,capture_output=True,env=env,timeout=45)
            assert bool(r.returncode)==fail,(ops,r.stderr.decode()[:500]);return r.stderr.decode() if fail else json.loads(r.stdout)
        fixtures={
            'api/profile.ts':'export class ProfileController {\n getProfileInfoV2(){return "STORED_CANARY"}\n loadQuotaInfo(){return 2}\n checkTrialEligibility(){return true}\n}\n',
            'billing/service.ts':'export function getBillingMethod(){return 3}\n',
            'noise/profileInfo_billingMethod.ts':'export function unrelatedNoise(){return 1}\n',
            'src/upgrade/updater.ts':'export function normalizeVersion(v:string){return v}\nexport function resolveLatestVersion(){return normalizeVersion("1")}\nexport function runUpgrade(){return resolveLatestVersion()}\n',
            'src/db/valve.ts':'export class Valve {\n check(){this.fire()}\n drain(){return 1}\n fire(){this.drain()}\n}\n',
            'symbols.ts':'export class WidgetService{}\nexport class WidgetFactory{}\nexport function writeThisCheck(){return 1}\nexport class CachCacheCaches{}\nexport class WidgetsWidget{}\nexport class ResolutionPlanner{}\nexport class ResolutionCatalog{}\nexport function base64Encode(){return 6}\nexport function writeConfig(){return 0}\n',
            'duplicate.ts':'export class FooBarFooBaz {}\n',
            'private.yaml':'billingMethod: PRIVATE_VALUE_SENTINEL\n',
            'broad.ts':'\n'.join('export class CommonGroup'+str(i)+' {}' for i in range(40)),
        }
        def put():
            for n,s in fixtures.items():
                p=src/n;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(s)
        put();sib=w/'other';sib.mkdir();(sib/'junk.ts').write_text('export class WidgetPrivate{}\nexport function getProfileInfoV2(){return "FOREIGN_ARCHIVE_CANARY"}\n')
        other=[cli,'--db',db,'--repo','sibling','--json'];command(['index',sib,'--store-source'],other)
        for lane in ['default','retained']:
            put();command([('index' if lane=='default' else 'sync'),src,*(['--store-source'] if lane=='retained' else [])]);(src/'api/profile.ts').write_text('// DIRTY_WORKING_TREE_MARKER only')
            def ck(k,v):check(lane+': '+k,v)
            with subprocess.Popen([*args,'serve','--mcp'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,bufsize=0,env=env) as process:
                ss=client.Session(process);ss.send('initialize',{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'public-lexical','version':'1'}});ss.send('notifications/initialized',{},True)
                ck('only default explore grant',{t['name'] for t in ss.send('tools/list',{})['tools']}=={'spannercg_explore'})
                def ask(q):
                    r=command(['explore',q]);m=json.loads(ss.tool('explore',{'query':q}))
                    ck('CLI equals negotiated SDK '+q,r==m and r.get('revision') and all(n['repo']=='local' for n in r['nodes']))
                    return r
                def ranked(r):return [n for n in r['nodes'] if 'entryEvidence' in n]
                def names(r):return {n['name'] for n in ranked(r)}
                q=ask('profileInfo isTrialEligible quotaInfo billingMethod');raw=json.dumps(q,ensure_ascii=False)
                required={('getProfileInfoV2','api/profile.ts',2),('loadQuotaInfo','api/profile.ts',3),('getBillingMethod','billing/service.ts',1)}
                actual={(n['name'],n['filePath'],n['startLine']) for n in ranked(q) if n['kind'] in {'method','function'}}
                ck('three real field definitions, cited',required<=actual)
                ck('filename alone is not declaration evidence',not any(n['name']=='unrelatedNoise' and n.get('entryEvidence') in {'nameSegment','multipleNameTerms','distinctiveExact'} for n in q['nodes']))
                ck('privacy and no checkout fallback','FOREIGN_ARCHIVE_CANARY' not in raw and 'PRIVATE_VALUE_SENTINEL' not in raw and 'DIRTY_WORKING_TREE_MARKER' not in raw and ('STORED_CANARY' in raw)==(lane=='retained'))
                ck('no body without retention',lane=='retained' or not any(n.get('code',{}).get('text') for n in q['nodes']))
                single=ranked(ask('getBillingMethod'));ck('exact named primary',single and single[0]['name']=='getBillingMethod')
                for target,needle in [('widgets','WidgetFactory'),('résolutions','ResolutionPlanner'),('re\u0301solutions','ResolutionCatalog')]:
                    r=ask(target);ck('plural/normalized '+target,needle in names(r))
                both=ask('widgets widget');ck('plural and singular cannot manufacture two witnesses',not any(n['name']=='WidgetsWidget' and n.get('entryEvidence')=='multipleNameTerms' for n in both['nodes']))
                for ambiguous in ['cach cache caches','caches cache cach']:
                    a=ask(ambiguous);ck('ambiguous alias group votes once '+ambiguous,not any(n['name']=='CachCacheCaches' and n.get('entryEvidence')=='multipleNameTerms' for n in a['nodes']))
                only=ask('write this check');ck('filler-only words cannot corroborate actual callable',not any(n.get('entryEvidence') in {'nameSegment','multipleNameTerms'} for n in only['nodes']))
                fil=ranked(ask('src/db/valve.ts'));ck('exact file precedence',fil and fil[0]['filePath']=='src/db/valve.ts')
                r=ranked(ask('how does the upgrade flow check the latest version'));ck('prose collision does not displace upgrader',r and r[0]['filePath']=='src/upgrade/updater.ts')
                bag=ranked(ask('check drain fire'));ck('co-named file still first',bag and bag[0]['filePath']=='src/db/valve.ts')
                exact=ranked(ask('runUpgrade'));ck('shape-precise exact name remains first',exact and exact[0]['name']=='runUpgrade')
                scoped=ask('widgets path:never/');ck('absent explicit filter stays empty',not scoped['nodes'])
                scoped=ask('widgets kind:enum');ck('kind-filter miss stays empty',not scoped['nodes'])
                for word in ['write this','common','BarBaz']:
                    r=ask(word);ck('no alias evidence on '+word,not any(n.get('entryEvidence')=='nameSegment' for n in r['nodes']))
                r=ask('common');ck('ubiquitous lookup bounded',r['truncated'] and len(r['nodes'])<=32 and len(json.dumps(r,separators=(',',':'),ensure_ascii=False).encode())<=r['outputByteBudget'])
                observed[lane]={'revision':q['revision'],'field_paths':sorted([list(x) for x in actual if x in required]),'prose_first':ranked(ask('how does the upgrade flow check the latest version'))[0]['filePath'],'source_bytes':q['sourceBytes']}
                process.stdin.close();process.wait(timeout=12)
        scoped=json.loads(subprocess.run([cli,'--db',db,'--repo','sibling','--json','explore','getProfileInfoV2'],capture_output=True,check=True,env=env).stdout)
        check('sibling decoy real and selectable',any(n['name']=='getProfileInfoV2' and n['repo']=='sibling' for n in scoped['nodes']))
        check('unscoped multi-archive rejected','select a repo' in command(['explore','widgets'],[cli,'--db',db,'--json'],True))
    check('unchanged binary',digest(cli)==sha)
    out.write_text(json.dumps(dict(binary_sha256=sha,client_sha256=digest(CLIENT),harness_sha256=digest(__file__),checks=tests,observed=observed,passed=all(tests.values())),ensure_ascii=False,indent=2)+'\n')
    print(sum(tests.values()),len(tests),[k for k,v in tests.items() if not v]);return all(tests.values())
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);a=p.parse_args();raise SystemExit(0 if run(a.binary.resolve(),a.out.resolve()) else 1)
