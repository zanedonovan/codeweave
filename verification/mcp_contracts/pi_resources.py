"""Fresh Pi CLI/package runtime, temp profile, no account, direct config, or external network."""
import argparse,hashlib,json,os,shutil,subprocess,sys,tempfile
from pathlib import Path
from unittest.mock import patch
ROOT=Path(__file__).resolve().parents[2]; HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(ROOT/'verification/quality'))
import local_only, public_mcp
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def run(cli,pkg):
    spec=json.loads((pkg/'package.json').read_text())
    if spec['name']!='@earendil-works/pi-coding-agent' or spec['version']!='1.11.0':raise ValueError('expected exact Pi 1.11.0')
    node=Path(shutil.which('node')).resolve();pi=pkg/spec['bin']['pi']
    with tempfile.TemporaryDirectory() as tmp:
        w=Path(tmp).resolve();home=w/'home';agent=home/'pi';agent.mkdir(parents=True);repo=w/'empty-project';repo.mkdir();bin=w/'bin';bin.mkdir();(bin/'codeweave').symlink_to(cli)
        env=dict(PATH=str(bin)+':'+str(node.parent)+':'+os.defpath,HOME=str(home),PI_CODING_AGENT_DIR=str(agent),
                 XDG_DATA_HOME=str(home/'data'),XDG_CONFIG_HOME=str(home/'cfg'),XDG_CACHE_HOME=str(home/'cache'),PI_OFFLINE='1',NO_COLOR='1')
        if os.environ.get('LLVM_PROFILE_FILE'):env['LLVM_PROFILE_FILE']=os.environ['LLVM_PROFILE_FILE']
        with patch.object(local_only,'BLOCKED',('socket','connect','io_uring_setup')): offline=local_only.child_sandbox()
        def execute(*args):
            p=subprocess.run(args,cwd=repo,env=env,capture_output=True,preexec_fn=offline,timeout=60,text=True)
            if p.returncode:raise ValueError('subprocess failed '+Path(str(args[0])).name+' '+str(p.returncode)+' '+p.stderr[-450:])
            return p.stdout.strip()
        def vendor(*args):return execute(node,pi,*args)
        if execute(sys.executable,'-c',local_only.SOCKET_CONTROL)!='13' or vendor('--version')!='1.11.0':raise ValueError('no versioned offline control')
        src=w/'registered-local-package';shutil.copytree(ROOT/'plugin/pi',src);template=(src/'index.js').read_text()
        manifest=src/'package.json';m=json.loads(manifest.read_text());m['pi']['skills']=['./skills'];manifest.write_text(json.dumps(m))
        sk=src/'skills/local-fixture-skill';sk.mkdir(parents=True)
        for v in 'ab':
            code=w/('code-'+v);code.mkdir();(code/'demo.py').write_text('def pi_fixture_'+v+'(): pass\n')
            execute(cli,'--db',w/'index.db','--repo',v,'index',code)
        def variant(v):
            args=['--db',str(w/'index.db'),'--repo',v,'serve','--mcp','--tools','node,search']
            if template.count('args: ["serve", "--mcp"]')!=1: raise ValueError('unexpected checked-in Pi template')
            (src/'index.js').write_text(template.replace('args: ["serve", "--mcp"]','args: '+json.dumps(args)))
            (sk/'SKILL.md').write_text('---\nname: local-fixture-skill\ndescription: Resource state '+v+'\n---\nInert marker PI_FIXTURE_'+v+'\n')
            return args
        def observe(v):
            args=variant(v)
            payload=json.loads(execute(node,HERE/'pi_resources.mjs',pkg));cfg=payload['server']
            if not cfg or cfg['command']!='codeweave' or cfg['args']!=args: raise AssertionError('loaded descriptor not variant '+v)
            item=payload['skill'];sb=(sk/'SKILL.md').read_text()
            if item['description']!='Resource state '+v or item['body']!=sb or Path(item['filePath']).resolve()!=sk/'SKILL.md':
                raise AssertionError('skill did not resolve to registered local source')
            # Start only an exact already-validated fixture command, not arbitrary package configuration.
            with public_mcp.session([bin/'codeweave',*args],env,repo,w/'rpc.log') as (client,tools,protocol):
                for which,found in [(v,True),('b' if v=='a' else 'a',False)]:
                    name='pi_fixture_'+which;got=json.loads(client.tool('search',{'query':name}))
                    if got['repo']!=v or any(n['name']==name for n in got['nodes'])!=found:raise AssertionError('wrong MCP scope')
            return dict(marker=v,resource='registered local directory',skill_sha256=sha(sk/'SKILL.md'),extension_sha256=sha(src/'index.js'),tools=tools,protocol=protocol,own_marker=True,other_marker=False)
        variant('a');vendor('install',src)
        if str(src) not in vendor('list'):raise AssertionError('Pi package not registered')
        a=observe('a');b=observe('b')  # No package reinstall, command refresh or mutation of end-user config.
        vendor('remove',src)
        if str(src) in vendor('list') or not (src/'index.js').is_file():raise AssertionError('remove registration vs sources')
        removed=json.loads(execute(node,HERE/'pi_resources.mjs',pkg))
        if removed!={'server':None,'skill':None}:raise AssertionError('removed package still loaded')
        return dict(version='1.11.0',cli_sha256=sha(cli),pi_cli_sha256=sha(pi),pi_package_manifest_sha256=sha(pkg/'package.json'),node=execute(node,'--version'),
                    runner_sha256={f:sha(HERE/f) for f in ('pi_resources.py','pi_resources.mjs')},
                    A=a,B_changed_local_source_without_reinstall=b,remove_preserves_source_unregisters_both=True,
                    qualification='Linux, Pi install/list/remove plus its real fresh resource loader; controlled local package mutable in place. The returned descriptor was separately exercised over stdio (not a model session or an archive upgrade); Pi mcp list reads direct configs, not an oracle for extension registration. No real user profile, external network for Pi, or AGY test.')
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('binary',type=Path);p.add_argument('pi_package',type=Path);p.add_argument('output',type=Path)
    p.add_argument('--exact-assets',type=Path,help='verify current matching source/installed/archive assets instead of synthetic A/B variants')
    p.add_argument('--node',type=Path,help='explicit trusted Node executable for current-assets mode')
    for flag in ('binary','node','pi-cli','pi-manifest'):
        p.add_argument('--'+flag+'-sha256')
    a=p.parse_args()
    pins={'binary':a.binary_sha256,'node':a.node_sha256,'piCli':a.pi_cli_sha256,'piManifest':a.pi_manifest_sha256}
    if a.exact_assets is not None:
        if a.node is None or any(v is None for v in pins.values()):
            p.error('current-assets mode requires --node and all four SHA256 values')
        if a.output.exists() or a.output.is_symlink():p.error('current-assets receipt path must not already exist')
        from pi_current import run as run_current
        d=run_current(a.binary,a.pi_package,a.node,a.exact_assets,pins)
        with a.output.open('x') as out:out.write(json.dumps(d,indent=2)+'\n')
        print(d['version'],d['installedListedLoadedRemoved'])
    else:
        if a.node is not None or any(v is not None for v in pins.values()):
            p.error('explicit runtime pins require --exact-assets')
        d=run(a.binary.resolve(),a.pi_package.resolve());a.output.write_text(json.dumps(d,indent=2)+'\n');print(d['version'],d['remove_preserves_source_unregisters_both'])
