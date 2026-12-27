"""Public CLI and negotiated rmcp against explicit archives and unrelated cwd/root fixtures."""
import argparse, hashlib, importlib.util, json, os, subprocess, tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
ORDERED=HERE.parent/'mcp_scope/ordered.py'
spec=importlib.util.spec_from_file_location('wire',ORDERED);wire=importlib.util.module_from_spec(spec);spec.loader.exec_module(wire)
def sha(p):
    with open(p,'rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
READS={'query':['Alpha'],'callers':['Beta'],'callees':['Alpha'],'impact':['Beta'],'files':[],'node':['Alpha'],'affected':['a.ts']}
def run(cli,out,owned=False):
    import tomllib
    crate=HERE.parents[1]/'crates/cli/Cargo.toml'
    version=tomllib.loads(crate.read_text())['package']['version'];identity='codeweave '+version
    mark='OnlyInUnrelatedWorkspace';source_mark='private_body_canary';checks={}
    def test(name,ok):
        if name in checks:raise ValueError('duplicate control')
        checks[name]=bool(ok)
    before=sha(cli)
    tracker=None
    if owned:
        owned_spec=importlib.util.spec_from_file_location('owned_entrypoints',HERE/'owned.py')
        ownership=importlib.util.module_from_spec(owned_spec);owned_spec.loader.exec_module(ownership)
        tracker=ownership.Tracker(cli)
    with tempfile.TemporaryDirectory() as w:
        t=Path(w).resolve();home=t/'empty-home';home.mkdir();outside=t/'cwd';outside.mkdir()
        env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_','GOOGLE_'))}
        env.update(HOME=str(home),XDG_CONFIG_HOME=str(home/'cfg'),XDG_CACHE_HOME=str(home/'cache'))
        env.setdefault('LLVM_PROFILE_FILE',str(t/'ignored-%m-%p.profraw'))
        def cmd(*args,environment=None):
            command=[cli,*map(str,args)];selected=env if environment is None else environment
            if tracker is not None:return tracker.cli(command,cwd=outside,env=selected)
            return subprocess.run(command,cwd=outside,env=selected,input=b'',capture_output=True,timeout=30)
        for arg in ('version','-v','-version','--version','-V'):
            r=cmd(arg)
            test('standalone '+arg+' is the native release',r.returncode==0 and r.stdout.decode()==identity+'\n' and r.stderr==b'')
        r=cmd('index','-v',outside);test('a trailing -v is never a version shortcut',r.returncode!=0 and r.stdout==b'' and b'-v' in r.stderr)
        r=cmd('-v','index');test('extra positional token cannot trigger standalone version',r.returncode!=0 and r.stdout==b'')
        test('version and malformed argv leave the clean working dir intact',not list(outside.iterdir()) and not list(home.iterdir()))
        missing=t/'never'/'archive.sqlite';env_color=dict(env,FORCE_COLOR='1')
        for command,args in READS.items():
            r=cmd(command,'--help');test(command+' names selected archive and repository',r.returncode==0 and b'--repo' in r.stdout and b'published repository' in r.stdout and b'--db' in r.stdout and b'shared instance' not in r.stdout)
            r=cmd(command,*args,'--repo','absent','--db',missing)
            test(command+' fails closed on a missing archive',r.returncode!=0 and r.stdout==b'' and b'--db' in r.stderr and not missing.parent.exists())
        root=t/'project';root.mkdir();dec=t/'decoy';dec.mkdir();(root/'a.ts').write_text('export function Alpha(){return Beta();}\nexport function Beta(){return 1;}\n// '+source_mark+'\n')
        (dec/'b.ts').write_text('export function '+mark+'(){return 3;}\n')
        if tracker is not None: initial=ownership.inventory(t)
        db=t/'selected.sqlite';nested=dec/'.spannercg/index.sqlite3'
        for repo,project,archive in [('first',root,db),('second',dec,db),('decoy',dec,nested)]:
            p=cmd('--db',archive,'--repo',repo,'index',project)
            if p.returncode!=0:raise ValueError('fixture setup failed: '+p.stderr.decode()[-280:])
        def command_result(args):
            r=cmd(*args,environment=env_color)
            if not r.returncode:
                try:return r,json.loads(r.stdout)
                except ValueError:pass
            return r,{}
        for op,args in READS.items():
            r,data=command_result(['--db',db,op,*args,'--repo','first'])
            test(op+' reads selected repo without cwd graph',r.returncode==0 and data.get('repo')=='first' and data.get('revision') and mark.encode() not in r.stdout and source_mark.encode() not in r.stdout and b'\x1b[' not in r.stdout)
        for mode,extra in [('before',['--no-color','query','Alpha']),('after',['query','Alpha','--no-color']),('implicit',['query','Alpha'])]:
            r,data=command_result(['--db',db,'--repo','first',*extra])
            test(mode+' JSON stays unstyled even with FORCE_COLOR',r.returncode==0 and data.get('repo')=='first' and any(n['name']=='Alpha' for n in data.get('nodes',[])) and b'\x1b' not in r.stdout and b'\r' not in r.stdout)
        r,data=command_result(['--db',db,'--repo','second','query',mark]);test('second selector resolves its own indexed declaration',r.returncode==0 and data.get('repo')=='second' and any(n['name']==mark for n in data.get('nodes',[])))
        r=cmd('--db',db,'query','Beta');test('ambiguous two-repo archive does not select via cwd',r.returncode!=0 and r.stdout==b'')
        r=cmd('--db',db,'query','Alpha','--repo','absent');test('unpublished repo does not match by fallback',r.returncode!=0 and r.stdout==b'')
        r=cmd('--db',db,'--repo','first','query','--','-version')
        test('literal -version query operand is not a version invocation',r.returncode==0 and json.loads(r.stdout).get('repo')=='first')
        def trial(label,archive,repo=None,no_watch=False):
            args=[cli,'--db',archive,*(['--repo',repo] if repo else []),'serve','--mcp',*(['--no-watch'] if no_watch else [])]
            frames=[
              {'id':11,'method':'initialize','params':{'protocolVersion':'2025-11-25','capabilities':{'roots':{'listChanged':True}},'rootUri':dec.as_uri(),'workspaceFolders':[{'name':'other','uri':dec.as_uri()}],'clientInfo':{'name':'isolated-probe','version':'1'}}},
              {'method':'notifications/initialized','params':{}},
              {'id':12,'method':'tools/list','params':{}},
              {'id':13,'method':'tools/call','params':{'name':'spannercg_explore','arguments':{'query':'Alpha'}}},
              {'id':14,'method':'tools/call','params':{'name':'spannercg_explore','arguments':{'query':mark,'projectPath':str(dec)}}},
              {'id':15,'method':'tools/call','params':{'name':'spannercg_status','arguments':{}}}]
            try:
                replies=wire.exchange(args,frames,env=env,cwd=outside,**({'spawn':tracker.popen} if tracker is not None else {}))
            except (ValueError,BrokenPipeError,TimeoutError):replies=[{}]*5
            hello=replies[0].get('result',{}); tools=replies[1].get('result',{}).get('tools',[])
            test(label+' negotiated official server identity without requesting roots',hello.get('protocolVersion')=='2025-11-25' and hello.get('serverInfo',{}).get('name')=='codeweave' and hello.get('serverInfo',{}).get('version')==version)
            test(label+' roots capability gives no extra grants', [v['name'] for v in tools]==['spannercg_explore'] and 'projectPath' not in tools[0]['inputSchema']['properties'])
            if repo:
                output=replies[2].get('result',{});payload=json.loads(output['content'][0]['text']) if output.get('isError') is False else {}
                test(label+' explicit graph survives decoy root',payload.get('repo')==repo and payload.get('revision') and 'Alpha' in str(payload) and mark not in str(payload) and source_mark not in str(payload))
            else:test(label+' root hints do not open a graph',replies[2].get('result',{}).get('isError') is True and not missing.parent.exists())
            test(label+' explicit decoy path is denied, unlisted tools remain unavailable',replies[3].get('result',{}).get('isError') is True and replies[4].get('error',{}).get('code')==-32602 and mark not in str(replies[3:]))
        trial('default',missing);trial('no-watch',missing,no_watch=True);trial('bound',db,'first',True)
        test('empty HOME and inactive cwd remain clean',not list(home.iterdir()) and not list(outside.iterdir()) and not missing.parent.exists())
        if tracker is not None: final=ownership.inventory(t)
    test('same measured executable throughout',sha(cli)==before)
    doc=dict(binary_sha256=before,package_version=version,harness_sha256={str(p.relative_to(HERE.parent)):sha(p) for p in (Path(__file__).resolve(),ORDERED)},checks=checks)
    if tracker is not None:doc.update(tracker.receipt(initial,final))
    out.write_text(json.dumps(doc,indent=2)+'\n')
    print(f'{sum(checks.values())}/{len(checks)}',[k for k in checks if not checks[k]])
    return all(checks.values())
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('out',type=Path);p.add_argument('--owned',action='store_true');a=p.parse_args();raise SystemExit(0 if run(a.binary.resolve(),a.out.resolve(),owned=a.owned) else 1)
