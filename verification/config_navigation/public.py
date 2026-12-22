"""Public compatibility and migration probes. Only generated harmless markers, no user files."""
from pathlib import Path
import argparse,hashlib,json,os,sqlite3,subprocess,sys,tempfile
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'quality'))
from public_mcp import session
H=lambda p: hashlib.file_digest(open(p,'rb'),'sha256').hexdigest()
M='NAVIGATION_CANARY_731'
OLD_BODY='return 11031'
NEW_BODY='return 84277'
def run(exe,old):
    binds={p:H(p) for p in (exe,old)};checks=[]
    def test(name,actual):
        if not actual:raise AssertionError(name)
        checks.append(name)
    with tempfile.TemporaryDirectory() as tmp:
        base=Path(tmp).resolve();project=base/'project';project.mkdir();db=base/'x.sqlite';log=base/'server.log'
        env={**os.environ,'LLVM_PROFILE_FILE':str(base/'instrumented-%p.profraw'),'HOME':str(base)}
        cfg=project/'application.properties';cfg.write_text('server.port=7070\nuser.token '+M+'=not_a_key\n')
        yaml=project/'application.yml';yaml.write_text('other:\n  token: |\n    '+M+': not_a_key\n')
        ts=project/'code.ts';ts.write_text('export function entry() { '+OLD_BODY+'; }\n'); original=ts.read_bytes()
        def cmd(bin,*args,error=False):
            r=subprocess.run([bin,'--db',db,'--repo','r',*args],capture_output=True,env=env,timeout=30)
            s=(r.stderr+r.stdout).decode()
            if (r.returncode!=0)!=error:raise AssertionError('unexpected process exit: '+args[0]+': '+s[:350].replace(M,'[canary]'))
            return s
        def js(*args):return json.loads(cmd(exe,*args))
        def with_server():return session([exe,'--db',db,'--repo','r','serve','--mcp','--tools','all'],env,base,log)
        def get(c,tool,args):return json.loads(c.tool(tool,args))
        cmd(old,'index',project,'--store-source')
        with sqlite3.connect(f'file:{db}?mode=ro',uri=True) as conn:
            test('real pre-upgrade DB has value-derived key and no new protection index',conn.execute("select count(*) from node where kind='constant' and instr(qname,?)>0",(M,)).fetchone()[0]==1 and conn.execute("select count(*) from sqlite_schema where name='legacy_config_display'").fetchone()[0]==0)
        for args in [('query','server.port'),('query','server.port','--path',project,'--json'),('node','--file',cfg.name),('node','--file',cfg.name,'--path',project),('explore','port'),('callers','entry')]:
            refusal=cmd(exe,*args,error=True)
            test('pre-upgrade navigation blocked without echo: '+str(args[0])+('/local' if '--path' in args else ''),'reindex' in refusal and M not in refusal)
        with with_server() as (c,_,_):
            r=c.send('tools/call',{'name':'spannercg_node','arguments':{'symbol':'port','includeCode':True}})
            test('checkout-free legacy refusal is explicit',r.get('isError') and 'reindex' in str(r) and M not in str(r))
        cmd(exe,'sync',project,'--store-source')
        with sqlite3.connect(f'file:{db}?mode=ro',uri=True) as conn:
            test('sync discards prior value-derived graph identities',conn.execute("select count(*) from node where instr(data,?)>0",(M,)).fetchone()[0]==0)
        test('raw opted-in literal search still contains retained unredacted marker',any(M in m['snippet'] for m in js('code-search',M)['matches']))
        with with_server() as (c,_,_):
            for file,q in [(cfg,'user.token'),(yaml,'other.token')]:
                for label,tool,args in [('file','node',{'file':file.name}),('bare','node',{'symbol':'token','file':file.name,'includeCode':True}),('qualified','node',{'symbol':q,'includeCode':True}),('explore','explore',{'query':q+' token'}),('search','search',{'query':q})]:
                    data=get(c,tool,args);nodes=data.get('nodes',[])
                    test(file.suffix+' '+label+' selects real protected key without values',any(n['qualifiedName']==q and n['filePath']==file.name for n in nodes) and M not in json.dumps(data))
                    if tool in ('node','explore'):
                        code=data['code'] if label=='file' else next(n['code'] for n in nodes if n['qualifiedName']==q)
                        test(file.suffix+' '+label+' explicit withheld not missing',code.get('withheld') and not code['available'] and not code.get('text'))
                s=cmd(exe,'node','--path',project,'--file',file.name)
                test(file.suffix+' local retained key display',q.split('.')[-1] in s and M not in s and 'withheld' in s)
            ts.write_bytes(b'export const before = "disk changed";\n'+original.replace(OLD_BODY.encode(),NEW_BODY.encode()))
            n=get(c,'node',{'symbol':'entry','includeCode':True})['nodes'][0]
            test('snapshot retains old body+range after insertion',n['startLine']==1 and OLD_BODY in n['code']['text'] and NEW_BODY not in n['code']['text'])
            e=get(c,'explore',{'query':'entry'})
            test('explore does not mis-slice drifted checkout',OLD_BODY in str(e) and NEW_BODY not in str(e))
            ts.unlink();test('removed file remains available from retained revision',OLD_BODY in c.tool('node',{'symbol':'entry','includeCode':True}))
        ts.write_bytes(b'export const before = "disk changed";\n'+original.replace(OLD_BODY.encode(),NEW_BODY.encode()));cmd(exe,'sync',project,'--store-source')
        n=js('node','entry','--include-code')['nodes'][0]
        test('sync publishes new matching body and coordinates',NEW_BODY in n['code']['text'] and n['startLine']==2 and OLD_BODY not in n['code']['text'])
        cmd(exe,'sync',project,'--no-store-source')
        test('raw retrieval revoked by unretained sync',not js('code-search',M)['matches'])
        with with_server() as (c,_,_):
            n=get(c,'node',{'symbol':'entry','includeCode':True})['nodes'][0];test('present local checkout never implicitly read by MCP',not n['code']['available'] and 'not retained' in n['code']['reason'])
            y=get(c,'node',{'file':yaml.name});test('protected vs unretained stays distinct',y['code']['withheld'] and not y['code']['available'])
            ts.write_bytes(ts.read_bytes());test('explicit local identical rewrite uses verified bytes',NEW_BODY in cmd(exe,'node','--path',project,'entry'))
            ts.write_text('export function entry() { return 31103; }\n')
            s=cmd(exe,'node','--path',project,'entry',error=True)
            test('explicit local drift refused, no incorrect slice','31103' not in s and 'differs from the indexed revision' in s)
            yaml.unlink();s=cmd(exe,'node','--file',yaml.name,'--path',project)
            test('missing protected local file not read as fallback','withheld' in s and M not in s)
        test('no canary in real SDK server logs',M.encode() not in log.read_bytes())
    if any(H(p)!=v for p,v in binds.items()):raise ValueError('binary changed')
    return {'native_sha256':binds[exe],'old_native_sha256':binds[old],'script_sha256':H(__file__),'checks':checks,'scope':'Default snapshot-based MCP, explicit local -p, raw retention, intentional old DB reindex boundary. Harmless generated markers only; no full original-runtime equivalence.'}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('legacy',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    res=run(a.binary.resolve(),a.legacy.resolve());a.out.write_text(json.dumps(res,indent=2)+'\n');print(len(res['checks']),'passed')
