"""Use actual checkout, cooperative writer lock, CLI, embedded clone and linked worktree."""
import argparse,fcntl,hashlib,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
def run(cli):
    with tempfile.TemporaryDirectory() as tmp:
        tmp=Path(tmp).resolve();p=tmp/'checkout';p.mkdir();db=tmp/'index.db';cfg=p/'spannercg.json'
        def call(*args,ok=True):
            r=subprocess.run([cli,'--db',db,'--repo','one',*args],capture_output=True,timeout=30)
            assert (r.returncode==0)==ok,(r.args,r.returncode,r.stderr.decode()[-500:])
            return r.stdout
        def project(*a,root=p,ok=True):
            b=call('project-config',root,*a,ok=ok);return json.loads(b) if ok else None
        def git(root,*args):
            subprocess.run(['git','-C',root,'-c','user.name=fixture','-c','user.email=test@invalid','-c','commit.gpgsign=false','-c','core.hooksPath=/dev/null',*args],env={**os.environ,'GIT_CONFIG_GLOBAL':'/dev/null','GIT_CONFIG_NOSYSTEM':'1'},check=True,stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,timeout=15)
        assert not project()['includeIgnored'] and not list(p.iterdir()) and not db.exists()
        assert project('--add','ignored/pkg')['added']==1 and not list(p.iterdir())
        for s in ('../escape','/absolute','**/','!rule','.git','a//b',''):
            project('--add',s,'--apply',ok=False)
        assert not list(p.iterdir())
        private=tmp/'other';private.write_text('{"ignoredMarker":"private"}')
        for link in ('hard','sym'):
            if link=='hard':os.link(private,cfg)
            else:cfg.symlink_to(private)
            project('--add','ignored/pkg','--apply',ok=False);assert private.read_text()=='{"ignoredMarker":"private"}';cfg.unlink()
        cfg.write_text('{"includeIgnored":"wrong"}');old=cfg.read_bytes();project('--add','ignored/pkg','--apply',ok=False);assert cfg.read_bytes()==old and not list(p.glob('*.lock'))
        cfg.write_text('{"extensions":{".foo":"python",".foo":"typescript"}}')
        original=cfg.read_bytes();project('--add','ignored/pkg','--apply',ok=False);assert cfg.read_bytes()==original and not list(p.glob('*.lock'))
        alias=tmp/'alias';alias.symlink_to(p,target_is_directory=True);project('--add','ignored/pkg','--apply',root=alias,ok=False)
        cfg.write_text('{"custom":{"v":123},"exclude":["ignored/other/"]}');old=cfg.read_bytes()
        lock=p/'spannercg.json.codeweave.lock'
        with open(lock,'wb') as l:
            fcntl.flock(l,fcntl.LOCK_EX);project('--add','ignored/pkg','--apply',ok=False);assert cfg.read_bytes()==old
        owned=p/'ignored/pkg';owned.mkdir(parents=True);(p/'ignored/other').mkdir()
        (p/'.gitignore').write_text('ignored/\n');(p/'base.ts').write_text('export const base=1;\n')
        git(owned,'init','--quiet');(owned/'real.ts').write_text('export function childEntry(){}\n');git(owned,'add','.');git(owned,'commit','-qm','fixture')
        git(owned,'worktree','add','--detach',str(p/'ignored/linked'),'HEAD')
        git(p/'ignored/other','init','--quiet');(p/'ignored/other/x.ts').write_text('export const excluded=3;')
        def files():
            return {f['path'] for f in json.loads(call('files','--format','flat'))['files']}
        call('index',p);initial=files();assert 'ignored/pkg/real.ts' not in initial and 'base.ts' in initial
        additions=['--add','ignored/pkg','--add','ignored/linked','--add','ignored/other']
        applied=project(*additions,'--apply');assert applied['added']==3 and applied['written'] and json.loads(cfg.read_text())['custom']=={'v':123}
        intact=cfg.read_bytes();assert not project(*additions,'--apply')['written'] and cfg.read_bytes()==intact
        assert call('index',p,'--quiet')==b'';final=files();assert 'ignored/pkg/real.ts' in final and 'ignored/linked/real.ts' not in final and 'ignored/other/x.ts' not in final
        (owned/'real.ts').unlink();call('index',p);assert 'ignored/pkg/real.ts' not in files()
        with sqlite3.connect(db) as cx:
            before=cx.execute('select revision from repo where id="one"').fetchone();cx.execute('pragma user_version=4242')
        call('index',p,ok=False)
        with sqlite3.connect(db) as cx:
            assert cx.execute('pragma user_version').fetchone()==(4242,) and cx.execute('select revision from repo where id="one"').fetchone()==before
        return dict(unknown_schema_preserved=True,binary_sha256=hashlib.sha256(cli.read_bytes()).hexdigest(),dry_run_no_writes=True,invalid_pattern_and_symlink_hardlink_refused=True,lock_contents_preserved=True,actual_git_embedded_only=True,linked_checkout_and_explicit_exclude_preserved=True,quiet_published=True,idempotence=True,deleted_source_removed=True)
if __name__=='__main__':
    arg=argparse.ArgumentParser(description=__doc__);arg.add_argument('--cli',type=Path,required=True);arg.add_argument('--out',type=Path,required=True);o=arg.parse_args();a=run(o.cli.resolve());o.out.write_text(json.dumps(a,indent=2)+'\n');print(a)
