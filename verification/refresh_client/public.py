"""Real, confined old/current refresh/authorization/collision scenarios on three temporary profiles."""
import argparse,hashlib,json,os,stat,subprocess,sys,tempfile,tomllib
from pathlib import Path
def h(f):return hashlib.sha256(Path(f).read_bytes()).hexdigest()
def run(exe):
    before_hash=h(exe);checks=[]
    def ck(title,ok):
        if not ok:raise AssertionError(title)
        checks.append(title)
    with tempfile.TemporaryDirectory() as w:
        home=Path(w).resolve();env={**os.environ,'HOME':str(home),'XDG_CONFIG_HOME':str(home),'LLVM_PROFILE_FILE':os.environ.get('LLVM_PROFILE_FILE',str(home/'prof-%p.profraw'))};db=home/'index.sqlite'
        def cli(*args,error=False,repo='verify'):
            r=subprocess.run([exe,'--db',db,'--repo',repo,*args],capture_output=True,env=env,cwd=home,timeout=15)
            if error:
                if not r.returncode:raise AssertionError('unsafe condition accepted '+str(args[:1]))
                if b'CANARY_UNRELATED_VALUE' in r.stderr:raise AssertionError('error leaked unrelated content')
                return r.stderr
            if r.returncode:raise RuntimeError('unexpected command failure: '+r.stderr.decode()[-150:])
            return json.loads(r.stdout)
        old=home/'previous-codeweave';marker=home/'executed-never'
        old.write_text('#!/bin/sh\ntouch "'+str(marker)+'"\n');old.chmod(0o700)
        for label in ('codex','pi','antigravity'):
            prefix=label+': ';d=home/label;d.mkdir()
            path=Path(cli('client-profile','--client',label,'--profile-root',d)['target'])
            def go(*args,err=False,prev=old,target=path,repo='verify'):
                return cli('refresh-client','--client',label,'--target',target,'--from-executable',prev,*args,error=err,repo=repo)
            ck(prefix+'absent parent not created',go('--apply')['status']=='notConfigured' and not path.parent.exists())
            cli('prepare-client-dir','--client',label,'--profile-root',d,'--apply')
            ck(prefix+'absent file not installed',go('--apply')['status']=='notConfigured' and not path.exists())
            peer='CANARY_UNRELATED_VALUE';base=('# keep before\n[custom]\nname="'+peer+'"\n' if label=='codex' else '{ "approvals": [], "sibling" : "'+peer+'" }\n').encode()
            path.write_bytes(base);meta=path.stat()
            ck(prefix+'existing config with missing entry unchanged',go('--apply')['status']=='notConfigured' and path.read_bytes()==base and path.stat().st_ino==meta.st_ino)
            cli('install','--client',label,'--target',path,'--apply')
            current=path.read_text();obj=tomllib.loads(current) if label=='codex' else json.loads(current)
            entry=obj['mcp_servers' if label=='codex' else 'mcpServers']['codeweave']
            ck(prefix+'ordinary product install produced exact descriptor',set(entry)=={'command','args'} and entry['command']==str(exe))
            stale=current.replace(str(exe),str(old));assert stale!=current
            # A second simultaneous old path occurs in unrelated user data. It is not ours.
            if label=='codex':
                stale+='# an operator comment\n[[history]]\ncmd="'+str(old)+'"\n'
            else:
                stale=stale.replace('{','{ "unrelated_previous_launcher" : '+json.dumps(str(old))+',',1)
            key=('"'+str(old)+'"');expected=stale.replace('command = '+key,'command = '+json.dumps(str(exe)),1) if label=='codex' else stale.replace('"command":'+key,'"command":'+json.dumps(str(exe)),1)
            if expected==stale and label!='codex':expected=stale.replace('"command": '+key,'"command": '+json.dumps(str(exe)),1)
            assert expected!=stale
            path.write_text(stale);path.chmod(0o640)
            old_inode=path.stat().st_ino
            ck(prefix+'dry run changes no bytes or inode',go()['status']=='wouldRefresh' and path.read_text()==stale and path.stat().st_ino==old_inode)
            go('--apply',repo='wrong',err=True);ck(prefix+'wrong repository does not replace',path.read_text()==stale)
            go('--apply',prev=home/'not-the-previous-binary',err=True);ck(prefix+'another old command not claimed',path.read_text()==stale)
            ck(prefix+'apply preserves every sibling byte and POSIX mode',go('--apply')['status']=='refreshed' and path.read_text()==expected and stat.S_IMODE(path.stat().st_mode)==0o640)
            fixed_inode=path.stat().st_ino
            ck(prefix+'already current is idempotent',go('--apply')['status']=='unchanged' and path.stat().st_ino==fixed_inode)
            ck(prefix+'normal discover recognizes refreshed entry',cli('client-profile','--client',label,'--profile-root',d)['entryState']=='matching')
            cli('uninstall','--client',label,'--target',path,'--apply')
            ck(prefix+'normal uninstall removes only current server',cli('client-profile','--client',label,'--profile-root',d)['entryState']=='absent' and peer in path.read_text())
            # Parser spans, not string replacements or pretty printing: header-like
            # text inside a real multiline string and escaped managed JSON keys survive.
            if label=='codex':
                variant=stale.replace('[mcp_servers.codeweave]', '[ "mcp_servers" . "codeweave" ]').replace('command = ', '"command" = ',1)
                variant+='\n[notes]\nbody = "\"\"line one\n[mcp_servers.codeweave]\nline three\"\"\"\n'
                variant_expected=variant.replace('"command" = '+key,'"command" = '+json.dumps(str(exe)),1)
            else:
                variant=stale.replace('"mcpServers"',r'"mcp\u0053ervers"',1).replace('"codeweave"',r'"code\u0077eave"',1).replace('"command"',r'"comm\u0061nd"',1)
                variant_expected=expected.replace('"mcpServers"',r'"mcp\u0053ervers"',1).replace('"codeweave"',r'"code\u0077eave"',1).replace('"command"',r'"comm\u0061nd"',1)
            path.write_text(variant)
            ck(prefix+'quoted/escaped parsed managed field only',go('--apply')['status']=='refreshed' and path.read_text()==variant_expected)
            if hasattr(os,'setxattr') and sys.platform=='linux':
                path.write_text(stale)
                os.setxattr(path,'user.codeweave_fixture',b'benign')
                go('--apply',err=True);ck(prefix+'extended file attributes not discarded',os.getxattr(path,'user.codeweave_fixture')==b'benign' and path.read_text()==stale)
                os.removexattr(path,'user.codeweave_fixture')
            if label=='codex':
                cases=[stale.replace('command =', 'custom = "CANARY_UNRELATED_VALUE"\ncommand =',1),stale.replace('command =','command = false\ncommand =',1),stale.replace('args = [','args = ["--other", ',1),'[not-complete\n']
            else:
                desc=json.dumps(dict(command=str(old),args=entry['args']))
                cases=['{"mcpServers":{"codeweave":'+desc[:-1]+',"env":{"private":"CANARY_UNRELATED_VALUE"}}}}',
                    '{"mcpServers":{"codeweave":'+desc+',"codeweave":'+desc+'}}',
                    '{"mcpServers":{"codeweave":'+desc[:-1]+',"command":"'+str(old)+'"}}}',
                    '{"mcpServers":{"codeweave":'+desc[:-1]+',"args":[]}}}',
                    '{"mcpServers":{"codeweave":{"command":"'+str(old)+'","args":"wrong"}}}']
            for i,case in enumerate(cases):
                path.write_text(case);go('--apply',err=True);ck(prefix+'declined ambiguous/extra/invalid '+str(i),path.read_text()==case)
            path.write_text(stale);peer_file=d/('outside.'+path.suffix[1:]);peer_file.write_text(stale)
            path.unlink();path.symlink_to(peer_file);go('--apply',err=True);ck(prefix+'symlink leaf denied',peer_file.read_text()==stale);path.unlink()
            os.link(peer_file,path);go('--apply',err=True);ck(prefix+'hardlinked leaf denied',peer_file.read_text()==stale);path.unlink()
            foreign=d/'redirect';foreign.symlink_to(peer_file.parent,target_is_directory=True)
            go('--apply',target=foreign/peer_file.name,err=True);ck(prefix+'symlink ancestor denied',peer_file.read_text()==stale)
            ck(prefix+'no old launcher executed',not marker.exists())
            ck(prefix+'no abandoned staged file',not list(path.parent.glob('.codeweave-refresh-*')))
        ck('ordinary CLI refresh never creates graph DB',not db.exists())
    if h(exe)!=before_hash:raise ValueError('candidate changed')
    return dict(binary_sha256=before_hash,runner_sha256=h(__file__),checks=checks)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('out',type=Path)
    a=p.parse_args();d=run(a.binary.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n');print(len(d['checks']),'passed')
