"""Observe a real offline Codex add/remove/reinstall, not an automatic package upgrade."""
import argparse,hashlib,json,os,shutil,subprocess,sys,tempfile
from pathlib import Path
from unittest.mock import patch
ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'verification/quality'))
import local_only
from public_mcp import session
def digest(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def run(cli,codex):
    with tempfile.TemporaryDirectory() as working:
        w=Path(working).resolve();home=w/'home';ch=home/'codex';ch.mkdir(parents=True)
        market=w/'market';market.mkdir()
        for src in ('plugin','.agents'):shutil.copytree(ROOT/src,market/src)
        # Tokio signal handling uses an anonymous local socket pair. The client
        # and its subprocesses still cannot create sockets or call connect.
        with patch.object(local_only,'BLOCKED',('socket','connect','io_uring_setup')):
            offline=local_only.child_sandbox()
        bindir=w/'bin';bindir.mkdir();(bindir/'codeweave').symlink_to(cli)
        env=dict(PATH=str(bindir)+':/usr/bin:/bin',HOME=str(home),CODEX_HOME=str(ch),NO_COLOR='1',
                 XDG_CACHE_HOME=str(home/'cache'),XDG_CONFIG_HOME=str(home/'config'))
        if os.environ.get('LLVM_PROFILE_FILE'):env['LLVM_PROFILE_FILE']=os.environ['LLVM_PROFILE_FILE']
        def execute(cmd):
            p=subprocess.run(cmd,cwd=w,env=env,preexec_fn=offline,capture_output=True,timeout=30,text=True)
            if p.returncode:raise RuntimeError('client action failed: '+str(cmd[1:3]))
            return p.stdout
        if execute([sys.executable,'-c',local_only.SOCKET_CONTROL]).strip()!='13':raise ValueError('missing offline control')
        version=execute([codex,'--version']).strip()
        db=w/'graph.db';scope={}
        for i in ('a','b'):
            pr=w/('source-'+i);pr.mkdir();symbol='sample_scope_'+i
            (pr/'demo.py').write_text('def '+symbol+'():\n    return 17\n')
            execute([cli,'--db',db,'--repo',i,'index',pr])
        manifest=market/'plugin/.codex-plugin/plugin.json';loc=Path('skills/codeweave/SKILL.md')
        srcskill=market/'plugin'/loc
        original=srcskill.read_text()
        def variant(i):
            for f in (manifest,market/'plugin/plugin.json',market/'plugin/.antigravity-plugin/plugin.json'):
                m=json.loads(f.read_bytes());m['version']='0.1.0' if i=='a' else '0.1.1'
                f.write_text(json.dumps(m))
            srcskill.write_text(original+'\nLocal verification marker: fixture-'+i+'\n')
            (market/'plugin/.mcp.json').write_text(json.dumps({'mcpServers':{'codeweave':{
                'command':'codeweave','args':['--db',str(db),'--repo',i,'serve','--mcp','--tools','search,node']}}}))
        variant('a');commands=[codex,'plugin']
        execute(commands+['marketplace','add',market])
        target='codeweave@codeweave-local'
        def install(i):
            raw=json.loads(execute(commands+['add',target,'--json']));cached=Path(raw['installedPath']).resolve(strict=True)
            version='0.1.0' if i=='a' else '0.1.1'
            expected=ch/'plugins/cache/codeweave-local/codeweave'/version
            if cached!=expected or raw['version']!=version or raw['pluginId']!=target:raise ValueError('cached client install identity mismatch: '+json.dumps({'expected':version,'cached_version_directory':cached.name,'reported_version':raw['version'],'plugin':raw['pluginId']}))
            return cached
        def probe(cached,i):
            if (cached/loc).read_text()!=original+'\nLocal verification marker: fixture-'+i+'\n':raise ValueError('cached skill content mismatch')
            server=json.loads((cached/'.mcp.json').read_bytes())['mcpServers']['codeweave']
            if server!={'command':'codeweave','args':['--db',str(db),'--repo',i,'serve','--mcp','--tools','search,node']}:raise ValueError('unexpected generated fixture launcher')
            # Exercise the actual cached declaration with the candidate. This is not a Codex model session.
            with session([bindir/server['command'],*server['args']],env,w,w/'rpc.log') as (client,tools,protocol):
                for which,expected in [(i,1),('b' if i=='a' else 'a',0)]:
                    name='sample_scope_'+which;r=json.loads(client.tool('search',{'query':name}))
                    if r['repo']!=i or len([n for n in r['nodes'] if n['name']==name])!=expected:raise ValueError('cached descriptor selected wrong graph')
            return {'version':cached.name,'installedPathRelativeToCODEX_HOME':str(cached.relative_to(ch)),'skill_sha256':digest(cached/loc),'descriptor_sha256':digest(cached/'.mcp.json'),'matched_own_marker':True,'excluded_other_marker':True,'protocol':protocol}
        a=install('a');scope['A']=probe(a,'a')
        variant('b');scope['A_after_market_source_change']=probe(a,'a')
        execute(commands+['remove',target])
        if a.exists():raise ValueError('old cached version remains after explicit client removal')
        b=install('b');scope['B_after_remove_add']=probe(b,'b')
        execute(commands+['remove',target])
        if b.exists():raise ValueError('new cached version remains after explicit client removal')
        return dict(client=version,client_sha256=digest(codex),cli_sha256=digest(cli),runner_sha256=digest(__file__),scope=scope,
                    old_cache_removed=True,new_cache_removed=True,network_denied_for_codex=True,
                    qualification='Synthetic plugin variants from the tracked local template; actual Codex CLI/cache, separately executed cached MCP command and real graph queries; no model, automatic refresh, Brew, published marketplace or other client.')
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('codex',type=Path);p.add_argument('out',type=Path)
    a=p.parse_args();d=run(a.binary.resolve(),a.codex.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n');print(d['client'],list(d['scope']))
