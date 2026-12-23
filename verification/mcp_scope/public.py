"""Live stdio and official rmcp HTTP bridge; explicit temporary HOME and cleared MCP environment."""
import argparse,hashlib,json,os,re,secrets,select,subprocess,tempfile,urllib.error,urllib.request
from pathlib import Path
from ordered import exchange
HERE=Path(__file__).resolve().parent
def sha(p):
    with open(p,'rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def run(cli,out):
    subject=sha(cli); checks={}; sections={}
    def check(label,ok):
        if label in checks:raise ValueError('duplicate control')
        checks[label]=bool(ok)
    def packet(name,params,i=None):
        m={'method':name,'params':params}
        if i is not None:m['id']=i
        return m
    def call(name,**args):return ('tools/call',{'name':'spannercg_'+name,'arguments':args})
    def payload(r):
        return json.loads(r['result']['content'][0]['text']) if r.get('result',{}).get('isError') is False else {}
    def denied(r):return r.get('result',{}).get('isError') is True
    def invalid(r):return r.get('error',{}).get('code')==-32602 and 'result' not in r
    with tempfile.TemporaryDirectory() as w:
        t=Path(w).resolve();home=t/'isolated-home';home.mkdir()
        env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_'))}
        env.update(HOME=str(home),XDG_CONFIG_HOME=str(home/'config'),XDG_CACHE_HOME=str(home/'cache'))
        env.setdefault('LLVM_PROFILE_FILE',str(t/'ignored-%m-%p.profraw'))
        db=t/'selected.db';outside=t/'outside';outside.mkdir(); root=t/'checkout';root.mkdir();nested=root/'service';nested.mkdir()
        a='first-operator-id'; b='second-operator-id'; priv='sourceOnlyScopeSentinel'; shadow='OtherArchiveDeclaration'
        f=root/'source.ts';f.write_text(f'// {priv}\nexport type PaymentMethod = {{ id: string }};\nexport function processPayment() {{ return 42; }}\n')
        other=t/'unrelated-source';other.mkdir();(other/'second.ts').write_text('export const OtherService = 1;\n')
        # Separate archive in the subproject must not be discovered via rootUri or projectPath.
        dec=t/'nested-input';dec.mkdir();(dec/'hidden.ts').write_text('export function '+shadow+'(){}\n')
        childdb=nested/'.codeweave/graph.sqlite';childdb.parent.mkdir()
        def command(ops,check=True):
            return subprocess.run([cli,*map(str,ops)],env=env,cwd=t,input=b'',capture_output=True,timeout=60,check=check)
        def stdio(ops=(),repo=None,database=db):
            return [cli,'--db',database,*(['--repo',repo] if repo else []),'serve','--mcp',*ops]
        def trial(cmd,ops):
            init=packet('initialize',dict(protocolVersion='2025-11-25',capabilities={},clientInfo=dict(name='scope',version='1'),rootUri=nested.as_uri()),1)
            fs=[init,packet('notifications/initialized',{}),packet('tools/list',{},2),*[packet(n,p,i+3) for i,(n,p) in enumerate(ops)]]
            result=exchange(cmd,fs,env=env,cwd=t)
            hello=result[0]['result'];assert hello['protocolVersion']=='2025-11-25'
            names={v['name'].removeprefix('spannercg_'):v['inputSchema'] for v in result[1]['result']['tools']}
            return hello['instructions'],names,result[2:]
        command(['--db',childdb,'--repo','nested','index',dec])
        missing=t/'never-created.sqlite'
        g,l,r=trial(stdio(database=missing),[call('explore',query=shadow),call('explore',query=shadow,projectPath=str(nested))])
        check('missing archive: catalog available but no implicit index',set(l)=={'explore'} and all(denied(x) for x in r) and not missing.exists())
        check('missing archive: rootUri never leaks the decoy',shadow not in json.dumps(r) and str(nested) not in g)
        command(['--db',db,'setup'])
        g,l,r=trial(stdio(),[call('explore',query=shadow),call('list_repos')])
        check('zero publications: published repo selection, no implicit grant',denied(r[0]) and invalid(r[1]) and set(l)=={'explore'})
        check('unbound sessions do not advertise projectPath','projectPath' not in l['explore']['properties'] and 'projectPath' not in g)
        check('unbound session gives repository selection instruction','published repo ID' in g)
        command(['--db',db,'--repo',a,'index',root])
        g,l,r=trial(stdio(['--tools','search,node,files']),[call('search',query='PaymentMethod',kind='type'),call('node',file='source.ts',includeCode=True)])
        check('single repo inferred; known type alias',payload(r[0]).get('repo')==a and any(n['name']=='PaymentMethod' and n['kind']=='type_alias' for n in payload(r[0])['nodes']))
        check('no retention: no source read-through',payload(r[1]) and priv not in json.dumps(r[1]))
        check('allowlist not widened or exposed in instructions',set(l)=={'search','node','files'} and 'spannercg_explore' not in g and a not in g and b not in g)
        check('search kind spelling advertised','type_alias' in l['search']['properties']['kind'].get('description',''))
        command(['--db',db,'--repo',b,'index',other])
        q='界'*1365+'a'; assert len(q.encode())==4096
        badkey='PrivateArgumentNameFixture'; query=lambda **kwargs:call('search',**kwargs)
        arguments=[query(query='PaymentMethod'),query(query='PaymentMethod',repo=a,kind='type'),query(query='OtherService',repo=b),query(query=shadow,repo=a),query(query='PaymentMethod',projectPath=str(nested)),query(query=q,repo=a),query(query=q+'b',repo=a),query(query=' '*4,repo=a),query(query='PaymentMethod',repo=a,**{badkey:True}),call('files',path='',repo=a),call('files',path=' ',repo=a),call('status')]
        def unbound(label,cmd,bridge=False):
            g,l,r=trial(cmd,arguments)
            check(label+' only configured inventory',set(l)=={'search','files'} and invalid(r[-1]))
            check(label+' no alias advertised',all('projectPath' not in row['properties'] for row in l.values()))
            check(label+' schema and byte limit',l['search']['properties']['query']['maxLength']==4096 and '4096 UTF-8 bytes' in l['search']['properties']['query'].get('description','') and '4096 UTF-8 bytes' in l['files']['properties']['path'].get('description',''))
            check(label+' scope guidance is nonenumerating',a not in g and b not in g and str(root) not in g and not any(w in g for w in ['spannercg_explore',shadow]))
            if bridge: check('bridge gives neutral discovery instruction','remote' in g and 'tools/list' in g and 'projectPath' not in g)
            check(label+' ambiguous is not auto selected',denied(r[0]) and a not in json.dumps(r[0]) and b not in json.dumps(r[0]))
            check(label+' explicit existing repo selects its snapshot',payload(r[1]).get('repo')==a and [n['name'] for n in payload(r[1])['nodes']]==['PaymentMethod'] and payload(r[2]).get('repo')==b and any(n['name']=='OtherService' for n in payload(r[2])['nodes']))
            check(label+' no nested archive routing',payload(r[3]).get('nodes')==[] and denied(r[4]) and str(nested) not in json.dumps(r[4]))
            check(label+' multibyte at byte cap accepted',payload(r[5]).get('nodes')==[])
            check(label+' encoded byte max distinct from blank',invalid(r[6]) and '4096 UTF-8 bytes' in r[6]['error']['message'] and invalid(r[7]) and 'blank' in r[7]['error']['message'] and q not in json.dumps(r[6],ensure_ascii=False))
            check(label+' unknown field cannot reflect its name',invalid(r[8]) and badkey not in json.dumps(r[8]))
            check(label+' empty files root vs whitespace',payload(r[9]).get('repo')==a and invalid(r[10]))
            return payload(r[1])['revision']
        rev=unbound('local stdio',stdio(['--tools','search,files']))
        g,l,r=trial(stdio(['--tools','search','--project-root',root],a),[query(query='PaymentMethod',projectPath=str(root),kind='type'),query(query='PaymentMethod',projectPath=str(nested),kind='type'),query(query='PaymentMethod',projectPath=str(root/'missing'),kind='type'),query(query=shadow,projectPath=str(nested)),query(query='PaymentMethod',projectPath=str(outside)),query(query='PaymentMethod',projectPath=str(root),repo=b),query(query='PaymentMethod',projectPath='../x')])
        check('bound path alias alone remains optional on declared tools',set(l)=={'search'} and l['search']['required']==['query'] and 'projectPath' in l['search']['properties'] and 'projectPath' in g)
        check('bound alias reveals neither path nor IDs',all(x not in g for x in [a,b,str(root)]))
        check('bound alias does not open nonexistent/nested paths',all(payload(x).get('revision')==rev and [n['name'] for n in payload(x)['nodes']]==['PaymentMethod'] for x in r[:3]) and payload(r[3]).get('nodes')==[])
        check('bound alias rejects outside, different repo and relative path',all(denied(x) for x in r[4:]))
        token=secrets.token_urlsafe(34);tf=t/'token';tf.write_text(token);tf.chmod(0o600)
        no_http=command(['--db',missing,'http','--listen','127.0.0.1:0','--token-file',tf],False)
        check('shared service never creates missing archive',no_http.returncode!=0 and not missing.exists())
        server=subprocess.Popen([cli,'--db',db,'http','--tools','search,files','--listen','127.0.0.1:0','--token-file',tf],cwd=t,env=env,stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,text=True)
        try:
            if not select.select([server.stderr],[],[],25)[0]:raise TimeoutError('no listener')
            url=re.search(r'(http://127\.0\.0\.1:[0-9]+/mcp)',server.stderr.readline())[1]
            unauth=urllib.request.Request(url,method='POST',data=b'{}',headers={'Content-Type':'application/json','Accept':'application/json, text/event-stream'})
            try: urllib.request.build_opener(urllib.request.ProxyHandler({})).open(unauth,timeout=10)
            except urllib.error.HTTPError as ex:check('endpoint requires its bearer',ex.code==401)
            else:check('endpoint requires its bearer',False)
            hrev=unbound('authenticated rmcp bridge', [cli,'connect','--url',url,'--token-file',tf],True)
            check('local and HTTP read same revision',hrev==rev)
        finally:server.terminate();server.wait(timeout=10)
        before=f.stat();x=command(['--db',missing,'--repo','temp','uninit',f],False)
        check('uninit rejects non-directory before config read',x.returncode!=0 and b'not a directory' in x.stderr and f.stat().st_mtime_ns==before.st_mtime_ns)
        empty=t/'empty';empty.mkdir()
        x=json.loads(command(['--db',missing,'--repo','temp','uninit',empty]).stdout)
        check('uninit dry-run missing file is harmless',x['mode']=='dryRun' and x['written'] is False and x['changeNeeded'] is False and not list(empty.iterdir()) and not missing.exists())
        sections['selected_revision']=rev; sections['catalogs']=['missing','zero publications','one','two','bound alias','authenticated shared','relayed stdio']
    check('subject unchanged',subject==sha(cli))
    out.write_text(json.dumps(dict(binary_sha256=subject,harness_sha256={p.name:sha(p) for p in (Path(__file__),HERE/'ordered.py')},checks=checks,**sections,scope='Actual same pinned archive, scope-aware rmcp stdio and bearer-authenticated HTTP via the official client, no auto-open of nested checkout, temporary HOME and ordinary public uninit controls. Every schema/protocol and OS exception is measured separately.'),indent=2)+'\n')
    print(f'{sum(checks.values())}/{len(checks)}', [k for k in checks if not checks[k]])
    return all(checks.values())
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);a=p.parse_args();raise SystemExit(0 if run(a.binary.resolve(),a.out.resolve()) else 1)
