#!/usr/bin/env python3
"""Linux real inotify, daemon, invalid configuration and out-of-tree repair without a second wake."""
import argparse,hashlib,importlib.util,json,os,re,secrets,shutil,signal,subprocess,sys,tempfile,time
from pathlib import Path
HERE=Path(__file__).resolve().parent
COMMON=HERE.parent/'reopen_bodies/control.py'
sp=importlib.util.spec_from_file_location('pending_http_client',COMMON)
api=importlib.util.module_from_spec(sp);sp.loader.exec_module(api)

def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def run(cli):
    if sys.platform!='linux':raise ValueError('Linux inotify counterfactual only')
    with tempfile.TemporaryDirectory() as work:
        t=Path(work);local=t/'codeweave';shutil.copy2(cli,local);cli=local
        root=t/'checkout';root.mkdir();other=t/'elsewhere';other.mkdir()
        src=root/'library.py';src.write_text('def marker_before_retry(): pass\n')
        config=root/'spannercg.json';config.write_text('{}\n')
        alias=other/'repair.json';os.link(config,alias)
        private=t/'token';token=secrets.token_urlsafe(34);private.write_text(token);private.chmod(0o600)
        db=t/'index';log=t/'log'
        argv=[str(cli),'--db',str(db),'--repo','watch-suite']
        env={**os.environ,'SPANNERCG_NO_WATCH':'0'}
        with log.open('wb') as err:
            p=subprocess.Popen([*argv,'daemon',str(root),'--listen','127.0.0.1:0','--token-file',str(private),
                  '--debounce-ms','120','--reconcile-secs','3600'],stderr=err,stdout=subprocess.DEVNULL,env=env)
            try:
                def ready():
                    if p.poll() is not None:raise AssertionError(log.read_text()[-600:])
                    s=log.read_text();m=re.search(r'read-only MCP endpoint (http://127\.0\.0\.1:[0-9]+)/mcp',s)
                    return m[1] if m and 'watch ready' in s else None
                url=api.wait(ready,'native watch registration')
                def state():
                    code,text=api.read_endpoint(url,token,query=('explore',{'query':'marker'}))
                    r=api.result(code,text)
                    return r['revision'],{(n['filePath'],n['name']) for n in r['nodes']}
                old,names=state();assert ('library.py','marker_before_retry') in names
                # Writing a different inode in an unwatched tree is not a checkout mutation.
                (other/'decoy.py').write_text('def marker_wrong_repo(): pass\n')
                # A repair via a hard link outside a directory watch should not wake it.
                # Establish this specific host/control first with a benign tracked input.
                alias.write_text('{"exclude":["**/*.py"]}\n')
                # A fresh scan of these bytes must remove the old known symbol. Otherwise
                # an unchanged revision would not prove the event was really missed.
                otherdb=t/'counterfactual-db'; check=[str(cli),'--db',str(otherdb),'--repo','control']
                subprocess.run([*check,'index',str(root)],check=True,env=env,capture_output=True,timeout=10)
                assert not json.loads(subprocess.check_output([*check,'query','marker_before_retry'],env=env))['nodes']
                time.sleep(.8)
                rev,names=state();assert rev==old and ('library.py','marker_before_retry') in names
                assert log.read_text().count('watch published')==1
                config.write_text('{"include": [\n') # invalid JSON, genuine publication error
                src.write_text('def marker_after_retry(): pass\n')
                api.wait(lambda:'invalid spannercg.json' in log.read_text(),'ordinary publication error',4)
                rev,names=state();assert rev==old and ('library.py','marker_after_retry') not in names
                alias.write_text('{}\n') # outside watched directory, no additional in-tree event
                def latest():
                    rev,names=state()
                    return rev if rev!=old and ('library.py','marker_after_retry') in names and not any(
                         n in ('marker_before_retry','marker_wrong_repo') for _,n in names) else None
                new=api.wait(latest,'retry without periodic rescue',6)
                assert json.loads(subprocess.check_output([*argv,'writer-status'],env=env))['writerActive'] is True
            finally:
                if p.poll() is None:p.send_signal(signal.SIGTERM)
                try:code=p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait();raise
                if code:raise RuntimeError('daemon failed to stop: '+str(code))
        assert not json.loads(subprocess.check_output([*argv,'writer-status'],env=env))['writerActive']
        return dict(host=sys.platform,reconcile_seconds=3600,recovery_deadline_seconds=6,
                    original_revision=old,recovered_revision=new,old_revision_readable_during_failed_sync=True,
                    outside_alias_negative_control=True,new_named_node_after_outside_only_repair=True,
                    foreign_decoy_absent=True,graceful_lease_release=True,
                    binary_sha256=digest(cli),verifier_sha256=digest(Path(__file__)),http_client_sha256=digest(COMMON))
if __name__=='__main__':
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--cli',type=Path,required=True);ap.add_argument('--out',type=Path,required=True)
    opt=ap.parse_args();d=run(opt.cli.resolve());opt.out.write_text(json.dumps(d,indent=2)+'\n');print(json.dumps(d))
