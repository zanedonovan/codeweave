"""Actual local SQLite CLI, optional authenticated HTTP and unchanged MCP inventory. No fake store or GUI."""
import argparse,contextlib,hashlib,html,json,os,re,secrets,select,subprocess,tempfile,urllib.error,urllib.parse,urllib.request
from pathlib import Path
H=lambda p: hashlib.sha256(Path(p).read_bytes()).hexdigest()
def run(cli,out):
    # Load the same actual transport helper before the HTTP child is acquired.
    from importlib.util import spec_from_file_location,module_from_spec
    helper=Path(__file__).resolve().parents[1]/'quality/public_mcp.py'
    spec=spec_from_file_location('client',helper)
    m=module_from_spec(spec);spec.loader.exec_module(m)
    tests={};responses={}; first=H(cli);processes=[]
    driver_hash,client_hash=H(__file__),H(helper)
    def check(k,v):
        assert k not in tests
        tests[k]=bool(v)
    with tempfile.TemporaryDirectory() as tmp:
        t=Path(tmp); project=t/'src';project.mkdir();db=t/'graph.db';err=t/'errors';token=secrets.token_urlsafe(34);tf=t/'read.token';tf.write_text(token);tf.chmod(0o600)
        env=os.environ.copy();env.setdefault('LLVM_PROFILE_FILE',str(t/'test-%p-%m.profraw'))
        args=[cli,'--db',db,'--repo','one']
        def command(ops,fail=False,launch=args):
            pid,r=m.owned_cli([*launch,*ops],env=env,cwd=t,timeout=60)
            m.process_receipt(processes,pid,'cli',r.returncode)
            if bool(r.returncode)!=fail:raise AssertionError(f"unexpected process status: {str(ops[0])}; {r.stderr[:240]!r}")
            return json.loads(r.stdout) if not fail else r.stderr.decode()
        def find(q,*options,fail=False):return command(['symbol-uses',q,*options],fail)
        def sync(retain=True):command(['sync',project]+(['--store-source'] if retain else []))
        def dec(name):return f'export function {name}(x:number) {{ return x+1; }}\n'
        src=(project/'dict.ts');src.write_text(dec('dictFind')+'// dictFindByHash must not match\n// <b>dictFind</b> is a lexical mention only\n')
        for n in range(15):
            (project/f'u{n:02}.ts').write_text("import {dictFind} from './dict';\n"+f'export function entry{n}() {{\n'+'  dictFind(1);\n'*(16-n)+'}\n')
        (project/'other.ts').write_text('// dictFind appears in an unrelated file; not a graph candidate\nexport const decoy=1;\n')
        (project/'application.yml').write_text('database:\n  token: benign_secret_canary_p18\n')
        hashes=m.fixture_inventory(project)
        sync()
        opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
        server=subprocess.Popen([*args,'http','--dashboard','--listen','127.0.0.1:0','--token-file',tf],cwd=t,env=env,stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,text=True)
        try:
            if not select.select([server.stderr],[],[],25)[0]:raise TimeoutError('no startup status')
            line=server.stderr.readline();url=re.search(r'(http://127\.0\.0\.1:[0-9]+)/mcp',line)[1]
            def http(fields,auth=token,headers=None):
                req=urllib.request.Request(url+'/dashboard?'+urllib.parse.urlencode(fields),headers={**({'Authorization':'Bearer '+auth} if auth else {}),**(headers or {})})
                try:
                    with opener.open(req,timeout=15) as r:return r.status,r.read().decode(),dict(r.headers)
                except urllib.error.HTTPError as ex:return ex.code,ex.read().decode(),dict(ex.headers)
            def paired(label,q,opts=(),**kw):
                got=find(q,*opts);code,body,h=http({'q':q,'repo':'one','mode':'uses','format':'json',**kw})
                check(label+' HTTP JSON = CLI', code==200 and json.loads(body)==got)
                check(label+' bounded + private',len(body.encode())<=got['outputByteBudget'] and 'benign_secret_canary_p18' not in body and next(v for k,v in h.items() if k.lower()=='cache-control')=='no-store')
                responses[label]={k:got[k] for k in ('revision','totalFiles','totalOccurrences','sourceUnavailable','truncated')};return got
            v=paired('page1','dictFind'); revision=v['revision'];files=v['files']
            check('definition first + lexical vs call', v['definitions']==[{'path':'dict.ts','line':1}] and files[0]['path']=='dict.ts' and files[0]['blocks'][0]['matchLines']==[1,3] and files[0]['occurrences']==2 and v['totalFiles']==16)
            v2=paired('page2','dictFind',('--offset','10','--at-revision',revision),offset=10,revision=revision)
            check('stable disjoint page',len(files)==10 and len(v2['files'])==6 and len({f['path'] for f in files+v2['files']})==16 and files==find('dictFind')['files'] and 'other.ts' not in str(files+v2['files']))
            check('word-bounded case-variant fallback',find('dictfind')['resolvedFrom']=='dictfind' and find('dictfind')['symbol']=='dictFind')
            check('bounded suggestion and file viewer',any(i['name']=='dictFind' for i in find('dictF','--suggest')['items']) and find('dictFind','--file','dict.ts')['matchLines']==[1,3])
            check('missing vs empty stored',find('unmentioned','--file','dict.ts')['sourceState']=='stored' and find('dictFind','--file','missing.c')['sourceState']=='notStored')
            check('protected file cannot disclose value',find('database','--file','application.yml')['sourceState']=='withheld' and find('database','--file','application.yml')['content'] is None)
            for bad in ['../dict.ts','/etc/passwd','C:/other','a//b','https://invalid.example/path','pkg/./x']:
                reason=find('dictFind','--file',bad,fail=True);check('deny unsupported path '+str(len(tests)),bad not in reason)
            html_code,view,_=http({'q':'dictFind','repo':'one','mode':'uses'})
            check('actual HTML component escapes code',html_code==200 and '&lt;b&gt;dictFind&lt;/b&gt;' in view and '<b>dictFind</b>' not in view)
            query={'q':'dictFind','mode':'uses','format':'json'}
            check('reject absent/wrong bearer',http(query,None)[0]==401 and http(query,'not-a-token')[0]==401)
            check('deny Origin and unknown scope',http(query,headers={'Origin':'http://localhost'})[0]==403 and http({**query,'repo':'zz-no-index'})[:2]==(400,'query unavailable; check repository, terms and revision'))
            check('malformed params no echo',http([*query.items(),('q','PRIVATE-ARG-X')])[0]==400 and 'PRIVATE-ARG-X' not in http([*query.items(),('q','PRIVATE-ARG-X')])[1])
            # Same names and file counts but new bytes: old page is never relabelled.
            src.write_text(src.read_text().replace('return x+1','return x+2'));sync()
            check('stale pin rejected on both surfaces','revision' in find('dictFind','--offset','10','--at-revision',revision,fail=True) and http({**query,'offset':10,'revision':revision})[0]==400)
            fresh=paired('new equal-size revision','dictFind');check('fresh after edit',fresh['totalFiles']==16 and fresh['revision']!=revision)
            (project/'twin.ts').write_text(dec('dictFind'));sync()
            twins=paired('ambiguous name','dictFind');check('distinct roots explicit',twins['ambiguousDefinitions'] and {x['path'] for x in twins['definitions']}=={'dict.ts','twin.ts'})
            (project/'large.ts').write_text("import {dictFind} from './dict';\nexport function big(){return dictFind(4)}\n"+'//'+('a'*263000))
            sync();big=paired('bounded large source','dictFind')
            check('over-size disposition',big['truncated'] and any(x['path']=='large.ts' and x['sourceState']=='overLimit' for x in big['sourceDispositions']))
            absent=paired('unknown','impossiblePreparedNameP18');check('unknown symbol not source missing',not absent['files'] and not absent['definitions'] and not absent['sourceUnavailable'])
            # New checkout bytes are not a navigation source. No reindex here.
            src.write_text(src.read_text()+'// DISK_ONLY_P18\n');check('snapshot viewer does not read current file','DISK_ONLY_P18' not in str(find('dictFind','--file','dict.ts')))
            sync(False);forget=paired('no retention','dictFind')
            check('source missing explicit',forget['sourceUnavailable'] and not forget['files'] and all(x['sourceState']=='notStored' for x in forget['sourceDispositions']))
            check('no-retention viewer',find('dictFind','--file','dict.ts')['content'] is None)
        finally:
            m.stop_http(server)
            m.process_receipt(processes,server.pid,'http',server.returncode)
        # Negotiate stdio and list the default surface from a fresh real process.
        with subprocess.Popen([*args,'serve','--mcp'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,env=env,bufsize=0) as p:
            try:
                s=m.Session(p);s.send('initialize',{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'check','version':'1'}});s.send('notifications/initialized',{},True)
                tools={x['name'] for x in s.send('tools/list',{})['tools']};check('no new default MCP grant',tools=={'spannercg_explore'});p.stdin.close()
                if p.wait(timeout=10)!=0:raise ValueError('MCP process did not shut down successfully')
                m.process_receipt(processes,p.pid,'mcp',p.returncode)
            finally:
                if p.poll() is None:
                    p.kill();p.wait(timeout=5)
        final_hashes=m.fixture_inventory(project)
        if H(__file__)!=driver_hash or H(helper)!=client_hash:raise ValueError('portal harness changed')
        check('same actual binary at exit',first==H(cli))
    out.write_text(json.dumps({'binary_sha256':first,'verifier_sha256':driver_hash,'client_sha256':client_hash,'fixture_sha256':hashes,'fixture_sha256_after':final_hashes,'processes':processes,'runtime':'actual local CLI, loopback HTTP, default stdio inventory; not browser UI', 'checks':tests,'responses':responses,'pass':all(tests.values())},indent=2)+'\n')
    print(sum(tests.values()),'/',len(tests),[k for k,val in tests.items() if not val]);return all(tests.values())
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);a=p.parse_args();raise SystemExit(0 if run(a.binary.resolve(),a.out.resolve()) else 1)
