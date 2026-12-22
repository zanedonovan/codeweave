"""Unix-only real CLI profile effects and negotiated stdio input boundaries.

These are product contracts, not votes from unmodified upstream Vitest bodies.
No real profile, credentials, client program, or external server is used.
"""
import argparse,hashlib,json,os,subprocess,sys,tempfile
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'quality'))
from public_mcp import session
def digest(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def run(bin):
    before=digest(bin); checks=[]; secret='INERT_PRIVATE_PROFILE_MARKER_015'
    def ck(name,v):
        if not v:raise AssertionError(name)
        checks.append(name)
    with tempfile.TemporaryDirectory() as work:
        w=Path(work).resolve();home=w/'home';home.mkdir()
        env=dict(os.environ,HOME=str(home));env.pop('SPANNERCG_REPO',None);env.pop('SPANNERCG_TOKEN_FILE',None)
        db=w/'graph.db';base=[bin,'--db',db,'--repo','scope']
        def cli(*args,fail=False):
            r=subprocess.run(base+list(args),cwd=w,env=env,capture_output=True,timeout=30)
            ck_visible=secret.encode() not in r.stdout+r.stderr
            if not ck_visible or ((r.returncode==0)==fail):raise RuntimeError('invalid command outcome for '+str(args[0]))
            return None if fail else json.loads(r.stdout)
        for k,rel in [('codex','.codex/config.toml'),('pi','.pi/agent/mcp.json'),('agy','.gemini/antigravity/mcp_config.json')]:
            path=home/rel;parent=path.parent;e=lambda cmd,*a,fail=False:cli(cmd,'--client',k,'--target',path,*a,fail=fail)
            ck(k+' missing tree removal creates no directory',e('uninstall','--apply')['written']==False and not parent.exists())
            parent.mkdir(parents=True)
            ck(k+' missing file removal creates no sidecar',e('uninstall','--apply')['written']==False and not list(parent.iterdir()))
            ck(k+' install preview creates no file',e('install')['changeNeeded']==True and not list(parent.iterdir()))
            ck(k+' installed same-user ordinary file',e('install','--apply')['written']==True and path.stat().st_mode&0o777==0o600)
            raw=path.read_bytes();ck(k+' repeat preserves bytes',not e('install','--apply')['written'] and path.read_bytes()==raw)
            alias=w/(k+'-alias');alias.symlink_to(parent,target_is_directory=True)
            for op in ('install','uninstall'):
                cli(op,'--client',k,'--target',alias/path.name,'--apply',fail=True)
                ck(k+' refuses symlink ancestor '+op,path.read_bytes()==raw)
            if sys.platform=='linux':
                os.setxattr(path,'user.fixture',b'harmless')
                for op in ('install','uninstall'):
                    e(op,'--apply',fail=True)
                    ck(k+' refuses to discard xattrs '+op,path.read_bytes()==raw and os.getxattr(path,'user.fixture')==b'harmless')
                os.removexattr(path,'user.fixture')
            if k=='agy':
                unified=home/'.gemini/config/mcp_config.json';unified.parent.mkdir()
                unified.write_text(json.dumps({'mcpServers':{'codeweave':{'env':{'dummy':secret}}}}));other=unified.read_bytes()
                args=['client-profile','--client','agy','--profile-root',home]
                both=cli(*args)['locations']
                ck('agy read-only reports both and exact preference',[(v['location'],v['preferred'],v['entryState']) for v in both]==[('legacy',False,'matching'),('unified',True,'conflict-or-invalid')])
            ck(k+' remove exact selected descriptor',e('uninstall','--apply')['written'] and b'codeweave' not in path.read_bytes())
            ck(k+' repeat deletion leaves state untouched',not e('uninstall','--apply')['written'])
            if k=='agy': ck('agy secondary target bytes were not modified',other==unified.read_bytes() and cli(*args)['locations'][0]['entryState']=='absent')
        ck('config operations created no DB',not db.exists())
        project=w/'project';project.mkdir();(project/'example.py').write_text('def example():\n    return 17\n')
        cli('index',project)
        outside=w/'not-configured-root';outside.mkdir();(outside/'private.py').write_text(secret)
        with session(base+['serve','--mcp','--tools','all'],env,w,w/'rpc.log') as (client,tools,protocol):
            queries=[('search',{'query':None}),('search',{'query':''}),('search',{'query':'example','limit':999999}),('callers',{'symbol':123}),
                     ('explore',{}),('impact',{'symbol':[]}),('node',{'symbol':False}),('callees',{'symbol':{}}),('search',{'query':'example','limit':'abc'}),
                     ('search',{'query':'example','limit':-5}),('search',{'query':'example','projectPath':str(outside)})]
            for i,(name,params) in enumerate(queries):
                try:
                    r=client.send('tools/call',{'name':'spannercg_'+name,'arguments':params})
                    refused=r.get('isError') is True and secret not in json.dumps(r)
                except ValueError as ex:refused=str(ex)=='tools/call returned a protocol error'
                ck('negotiated MCP rejects bad input '+name+'#'+str(i),refused)
            value=json.loads(client.tool('search',{'query':'example','limit':1}))
            ck('normal MCP query works after rejects',len(value['nodes'])==1 and value['nodes'][0]['name']=='example' and value['repo']=='scope')
        ck('no sentinel logged',secret.encode() not in (w/'rpc.log').read_bytes())
    ck('same candidate after check',digest(bin)==before)
    return dict(binary_sha256=before,harness_sha256=digest(__file__),stdio_client_sha256=digest(Path(__file__).resolve().parents[1]/'quality/public_mcp.py'),protocol=protocol,checks=checks,
                scope='Linux/macOS Unix file authority and real rmcp stdio; no all-IDE sweep, permission migration, raw Vitest count, actual user settings or hosted Brew claim.')
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('out',type=Path)
    a=p.parse_args();d=run(a.binary.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n');print(len(d['checks']),'passed')
