"""Real, isolated product install/detect/remove and Pi CLI. No user config, account, model or external server."""
import argparse,hashlib,json,os,selectors,subprocess,tempfile,tomllib
from pathlib import Path
from contextlib import closing
ROOT=Path(__file__).resolve().parents[2]
def demand(ok,msg):
    if not ok: raise ValueError(msg)
def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def mcp(command,args,env,work):
    with subprocess.Popen([command,*args],stdin=subprocess.PIPE,stdout=subprocess.PIPE,cwd=work,env=env) as proc,selectors.DefaultSelector() as sel:
        sel.register(proc.stdout,selectors.EVENT_READ)
        def request(method,id,**params):
            m={"jsonrpc":"2.0","method":method,"params":params}
            if id is not None:m["id"]=id
            proc.stdin.write(json.dumps(m).encode()+b'\n');proc.stdin.flush()
            if id is not None:
                demand(sel.select(10),"MCP timeout");out=json.loads(proc.stdout.readline(2_097_153))
                demand(out.get("id")==id and "error" not in out,"failed MCP response");return out["result"]
        try:
            request("initialize",1,protocolVersion="2025-11-25",capabilities={},clientInfo={"name":"configured-install-probe","version":"1"})
            request("notifications/initialized",None)
            tools=request("tools/list",2)["tools"];demand([t["name"] for t in tools]==["spannercg_explore"],"wrong default tools")
            ans=request("tools/call",3,name="spannercg_explore",arguments={"query":"private_installer_demo"})
            demand(not ans.get("isError") and "installer_fixture_231" in ans["content"][0]["text"],"source not returned")
            proc.stdin.close();demand(proc.wait(timeout=10)==0,"MCP exit failure")
        finally:
            if proc.poll() is None:proc.kill()
    return ["initialize","tools/list","tools/call:spannercg_explore"]

def run(cli,pi):
    before=digest(cli);rows=[]
    with tempfile.TemporaryDirectory() as tmp:
        base=Path(tmp).resolve();home=base/'home';home.mkdir();project=base/'checkout';project.mkdir();db=base/'graph.sqlite'
        suffix=home/'.pi/agent';env=dict(HOME=str(home),USERPROFILE=str(home),PI_CODING_AGENT_DIR=str(suffix),PI_OFFLINE="1",NO_COLOR="1",
            XDG_CONFIG_HOME=str(home/'cfg'),XDG_CACHE_HOME=str(home/'cache'),XDG_DATA_HOME=str(home/'data'),TMPDIR=str(base),
            PATH=os.pathsep.join([str(cli.parent),os.path.dirname(os.path.realpath(__import__('shutil').which('node'))),os.defpath]),SPANNERCG_DB=str(db),SPANNERCG_REPO="installer",LLVM_PROFILE_FILE=str(base/"%p.profraw"))
        def cmd(exe,*args,ok=True):
            r=subprocess.run([exe,*args],env=env,cwd=project,capture_output=True,text=True,timeout=60)
            demand((r.returncode==0)==ok,(r.stderr or r.stdout)[:380]);return r.stdout
        def cw(*args,ok=True):
            s=cmd(cli,"--db",db,"--repo","installer",*args,ok=ok);return json.loads(s) if ok else s
        (project/'demo.py').write_text("def private_installer_demo():\n    return 'installer_fixture_231'\n")
        cw("index",project,"--store-source")
        instructions={home/'.codex/AGENTS.md':"user-owned codex",home/'.gemini/GEMINI.md':"user-owned gemini"}
        for path,marker in instructions.items():path.parent.mkdir(exist_ok=True);path.write_text(marker)
        for id,rel,fmt in [('codex','.codex/config.toml','toml'),('antigravity','.gemini/antigravity/mcp_config.json','json'),('pi','.pi/agent/mcp.json','json')]:
            active=home/rel
            def look():return cw('client-profile','--client',id,'--profile-root',home)
            def edit(op,apply=True,ok=True):return cw(op,'--client',id,'--target',active,*(['--apply'] if apply else []),ok=ok)
            dry=cw('prepare-client-dir','--client',id,'--profile-root',home)
            demand(not dry['created'] and not active.is_file(),"unexpected preparation write")
            prep=cw('prepare-client-dir','--client',id,'--profile-root',home,'--apply');demand(not prep['configWritten'] and prep['config']==str(active),"unexpected prepared location")
            seed='[[history]]\nid=7\n\n[mcp_servers.sibling]\ncommand="unused"\n' if fmt=='toml' else json.dumps({'mcpServers':{'sibling':{'command':'not-installed-never-run','disabled':True}},'extra':'retain'})
            active.write_text(seed)
            demand(look()['entryState']=='absent' and edit('install',False)['written'] is False and active.read_text()==seed,'preview changed config')
            demand(edit('install')['written'] and look()['entryState']=='matching','installation not detected')
            saved=active.read_bytes();demand(not edit('install')['written'] and active.read_bytes()==saved,'not byte-idempotent')
            data=(tomllib.loads if fmt=='toml' else json.loads)(saved.decode());key='mcp_servers' if fmt=='toml' else 'mcpServers'
            owned=data[key]['codeweave'];demand(owned['command']==str(cli) and owned['args']==['--db',str(db),'--repo','installer','serve','--mcp'],'unexpected command')
            demand(data[key]['sibling']==(tomllib.loads if fmt=='toml' else json.loads)(seed)[key]['sibling'],'lost sibling')
            if fmt=='toml':demand(data['history']==[{'id':7}],'lost trailing data')
            if id=='antigravity':demand('type' not in owned and data[key]['sibling']['disabled'],'wrong AGY format')
            ops=mcp(owned['command'],owned['args'],env,project)
            if id=='pi':
                # Real Pi would attempt ordinary disabled-extension flags differently; remove our dummy sibling before starting it.
                standalone={key:{'codeweave':owned}};active.write_text(json.dumps(standalone))
                actual=json.loads(cmd(pi,'mcp','list','--json'));servers=actual['servers']
                demand(not actual['errors'] and len(servers)==1 and servers[0]['state']=='connected' and servers[0]['tools']==['spannercg_explore'],'real Pi did not discover configured MCP')
                active.write_bytes(saved)
            changed=saved.replace(str(cli).encode(),b'/safe/foreign-sibling-tool');active.write_bytes(changed)
            demand(look()['entryState']=='conflict-or-invalid','different owner accepted')
            edit('install',ok=False);edit('uninstall',ok=False);demand(active.read_bytes()==changed,'conflict overwritten')
            active.write_bytes(saved);demand(edit('uninstall')['written'] and look()['entryState']=='absent','uninstall ineffective')
            after=(tomllib.loads if fmt=='toml' else json.loads)(active.read_text())
            demand(after==(tomllib.loads if fmt=='toml' else json.loads)(seed),'uninstall changed siblings')
            rows.append(dict(client=id,profile=rel,explicit_directory_only=True,dry_run_no_write=True,byte_idempotent=True,owned_entry_only=True,foreign_config_preserved=True,mcp=ops))
        demand(all(p.read_text()==v for p,v in instructions.items()),'instructions changed')
        pkg=ROOT/'plugin/pi';cmd(pi,'install',pkg);demand(str(pkg) in cmd(pi,'list'),'real Pi package not installed')
        cmd(pi,'remove',pkg);demand(str(pkg) not in cmd(pi,'list'),'real Pi package not removed')
        result=dict(cli_sha256=before,pi_version=cmd(pi,'--version').strip(),pi_native_config_discovery=True,pi_local_plugin_install_list_remove=True,managed_user_profile=False,used_model=False,scenarios=rows)
    demand(digest(cli)==before,'candidate changed');return result
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('binary',type=Path);a.add_argument('pi',type=Path);a.add_argument('out',type=Path);p=a.parse_args()
    o=run(p.binary.resolve(),p.pi.resolve());p.out.write_text(json.dumps(o,indent=2)+'\n');print({k:o[k] for k in ('pi_version','pi_native_config_discovery','pi_local_plugin_install_list_remove')})
