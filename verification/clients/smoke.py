#!/usr/bin/env python3
"""Exercise locally installed clients in independent temporary profiles. No model or remote account."""
import argparse, json, os, shutil, subprocess, tempfile
from pathlib import Path

def main():
    parser=argparse.ArgumentParser()
    for name in ('codeweave','pi','agy','codex','node'):
        parser.add_argument('--'+name,default=name)
    parser.add_argument('--pi-package',type=Path,help='installed @earendil-works/pi-coding-agent package root (optional registry assertion)')
    args=parser.parse_args()
    root=Path(__file__).resolve().parents[2]
    bins={k:Path(shutil.which(getattr(args,k)) or '').resolve() for k in ('codeweave','pi','agy','codex','node')}
    assert all(v.is_file() for v in bins.values()),'required binary absent; supply explicit client paths'
    with tempfile.TemporaryDirectory() as temp:
        t=Path(temp);profile=t/'profile';profile.mkdir();codex=profile/'codex';codex.mkdir()
        # Do not pass real home, credentials, connector state or API endpoints to clients.
        env={k:os.environ[k] for k in ('PATH','LANG','TMPDIR','SYSTEMROOT') if k in os.environ}
        env.update(HOME=str(profile),CODEX_HOME=str(codex),PI_CODING_AGENT_DIR=str(profile/'pi'),XDG_CONFIG_HOME=str(profile/'cfg'),XDG_DATA_HOME=str(profile/'data'),XDG_CACHE_HOME=str(profile/'cache'),PI_OFFLINE='1',PATH=str(bins['codeweave'].parent)+os.pathsep+env['PATH'],SPANNERCG_DB=str(t/'graph.sqlite'))
        def call(name,*a):
            res=subprocess.run([bins[name],*a],env=env,cwd=t,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=60)
            if res.returncode!=0: raise RuntimeError(f'{name} {a[0]} failed: {res.stderr[-400:]}')
            return res.stdout
        versions={k:call(k,'--version').strip() for k in ('pi','codex','agy')}
        checkout=t/'checkout';checkout.mkdir();(checkout/'hello.py').write_text('def demo(): pass\n')
        call('codeweave','--repo','smoke','index',str(checkout))
        call('codex','plugin','marketplace','add',str(root))
        installed=call('codex','plugin','add','codeweave@codeweave-local','--json')
        assert 'codeweave' in installed
        call('codex','plugin','remove','codeweave@codeweave-local')
        agy=json.loads(call('agy','plugin','validate','--json',str(root/'plugin')))
        assert agy['components']['mcpServers']==1 and not any(i['severity']=='error' for i in agy.get('findings',[]))
        dedicated=t/'agy-only';dedicated.mkdir()
        for name in ('.antigravity-plugin','skills'):
            shutil.copytree(root/'plugin'/name,dedicated/name)
        shutil.copy(root/'plugin/mcp_config.json',dedicated/'mcp_config.json')
        call('agy','plugin','validate','--strict',str(dedicated))
        call('agy','plugin','install',str(root/'plugin'));inventory=json.loads(call('agy','plugin','list','--json'))
        assert any(p['name']=='codeweave' and p['enabled'] and p['mcpServers']==['codeweave'] for p in inventory)
        call('agy','plugin','uninstall','codeweave')
        call('pi','install',str(root/'plugin/pi'));assert str(root/'plugin/pi') in call('pi','list')
        call('pi','mcp','add','codeweave','--','codeweave','serve','--mcp')
        native=json.loads(call('pi','mcp','list','--json'))
        assert not native['errors'] and any(s['state']=='connected' and 'spannercg_explore' in s['tools'] for s in native['servers'])
        registered=None
        if args.pi_package:
            loader=(args.pi_package.resolve()/'dist/core/extensions/loader.js').as_uri()
            js="""const [url,ext]=process.argv.slice(1);const {createExtensionRuntime,loadExtensions}=await import(url);const rt=createExtensionRuntime();const r=await loadExtensions([ext],process.cwd(),undefined,rt);const v=rt.mcpServers.get('codeweave');if(r.errors.length||v?.config.command!=='codeweave'||String(v.config.args)!=='serve,--mcp')process.exit(1);"""
            call('node','--input-type=module','-e',js,loader,str(root/'plugin/pi/index.js'));registered=True
        print(json.dumps({'versions':versions,'os':os.uname().sysname,'codexMarketplaceInstallRemove':True,'agyPluginValidateInstallListRemove':True,'agyDedicatedStrictValidation':True,'piPackageInstallList':True,'piExtensionNativeRegistry':registered,'piNativeStdioToolDiscovery':['spannercg_explore'],'usedModel':False,'userProfileModified':False},indent=2))
if __name__=='__main__':main()
