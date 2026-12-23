"""Operational controls on disposable checkouts/archives, not additional upstream cases."""
import argparse, contextlib, hashlib, json, os, selectors, signal, sqlite3, subprocess, tempfile
from pathlib import Path

def sha(path):
    with open(path,'rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def measure(cli,probe):
    with tempfile.TemporaryDirectory() as work:
        d=Path(work);root=d/'checkout';root.mkdir();other=d/'sibling';other.mkdir();archive=d/'graph.sqlite';fresh=d/'fresh.sqlite'
        name='library.ts';real=root/name
        original='export function allowedLocal(){return "FIRST-CHECKED-LINE";}\n'
        restored='export function repairedLocal(){return "SECOND-CHECKED-LINE";}\n'
        real.write_text(original)
        (other/'sample.ts').write_text('export function ordinarySibling(){return "SIBLING-FIXTURE-ONLY";}\n')
        (root/'ignored-link').symlink_to(other,target_is_directory=True)
        env={k:v for k,v in os.environ.items()if not k.startswith(('CODEWEAVE_','SPANNERCG_','GIT_'))}
        env.update(HOME=str(d/'home'),GIT_CONFIG_NOSYSTEM='1',GIT_CONFIG_GLOBAL=os.devnull,NO_COLOR='1')
        Path(env['HOME']).mkdir()
        def raw(db,*args):return subprocess.run([cli,'--db',db,'--repo','suite',*args],capture_output=True,env=env,cwd=d,timeout=30)
        def output(db,*args):
            r=raw(db,*args)
            if r.returncode:raise RuntimeError('command failed: '+r.stderr.decode()[-400:])
            return r.stdout.decode()
        def ro(db):return sqlite3.connect(db.as_uri()+'?mode=ro',uri=True)
        @contextlib.contextmanager
        def closed(c):
            try:yield c
            finally:c.close()
        def facts(c):
            return {k:c.execute(sql).fetchall()for k,sql in {
                'revision':"SELECT id,revision FROM repo ORDER BY id",
                'files':"SELECT path,language,data,source FROM file ORDER BY path",
                'nodes':"SELECT id,name,path,kind,data FROM node ORDER BY id",
                'edges':"SELECT src,dst,kind,line,col,provenance FROM edge ORDER BY src,dst,kind,line,col"
            }.items()}
        def names(s):return [row[1] for row in s['nodes'] if row[3]=='function']
        def shell_json(db,*args):return json.loads(output(db,*args))
        output(archive,'index',root)
        assert json.loads(subprocess.check_output([probe,'existing',root,name],env=env)) is True
        assert 'FIRST-CHECKED-LINE' in output(archive,'node','-p',root,'allowedLocal')
        with closed(ro(archive))as pinned:
            pinned.execute('BEGIN')
            old=facts(pinned);assert names(old)==['allowedLocal']
            assert all(row[3] is None for row in old['files'])
            # This child holds exactly the sidecar used by the *real* CLI writer.
            # Only the PID directly returned by Popen is signalled.
            side=Path(str(archive)+'.writer.lock');inode=side.stat().st_ino
            owner=subprocess.Popen([probe,'leases',side],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
            try:
                def read():
                    with selectors.DefaultSelector()as s:
                        s.register(owner.stdout,selectors.EVENT_READ)
                        if not s.select(timeout=10):raise TimeoutError('no lease acknowledgement')
                    return json.loads(owner.stdout.readline())
                assert read() is True
                owner.stdin.write(b'["hold",1]\n');owner.stdin.flush();assert read()['ok']
                owner.stdin.write(b'["hold",2]\n');owner.stdin.flush();assert read()['ok'] is False
                assert shell_json(archive,'writer-status')['writerActive'] is True
                busy=raw(archive,'sync',root)
                assert busy.returncode!=0 and b'writer busy' in busy.stderr
                assert facts(pinned)==old
            finally:
                owner.kill();owner.wait(timeout=10)
                owner.stdin.close();owner.stdout.close();owner.stderr.close()
            assert owner.returncode==-signal.SIGKILL
            assert not shell_json(archive,'writer-status')['writerActive'] and side.stat().st_ino==inode
            # The normal, intentionally persistent marker does not itself block recovery.
            real.unlink();real.symlink_to(other/'sample.ts')
            assert json.loads(subprocess.check_output([probe,'existing',root,name],env=env)) is False
            denied=raw(archive,'node','-p',root,'allowedLocal')
            assert denied.returncode and b'SIBLING-FIXTURE-ONLY' not in denied.stdout+denied.stderr
            output(archive,'sync',root)
            with closed(ro(archive))as c:
                mid=facts(c);assert mid['files']==[] and mid['nodes']==[] and mid['revision']!=old['revision']
            real.unlink();real.write_text(restored);output(archive,'sync',root);output(fresh,'index',root)
            assert 'SECOND-CHECKED-LINE' in output(archive,'node','-p',root,'repairedLocal')
            with closed(ro(archive))as c,closed(ro(fresh))as e:
                new=facts(c);assert new==facts(e) and names(new)==['repairedLocal'] and new['revision']!=old['revision']
                assert facts(pinned)==old and all(row[3] is None for row in new['files'])
                node_id=next(x[0]for x in new['nodes'] if x[1]=='repairedLocal')
            # Controlled fixture DB writes only. Real SDK read distinguishes
            # opaque valid-JSON text from a mismatch in authoritative row fields.
            def batch():
                return subprocess.run([probe,'batch',archive],env=env,cwd=d,input=json.dumps([node_id]).encode(),
                    capture_output=True,timeout=15)
            with closed(sqlite3.connect(archive)) as mut:
                saved,=mut.execute('SELECT data FROM node WHERE id=?',(node_id,)).fetchone()
                mut.execute("UPDATE node SET data=json_set(data,'$.metadata',?) WHERE id=?",('{invalid annotation',node_id));mut.commit()
                good=batch();assert good.returncode==0 and json.loads(good.stdout)[node_id]['name']=='repairedLocal' and b'invalid annotation' not in good.stdout
                mut.execute('UPDATE node SET name=? WHERE id=?',('different name',node_id));mut.commit()
                damaged=batch();assert damaged.returncode!=0 and not damaged.stdout and b'invalid indexed node' in damaged.stderr and b'different name' not in damaged.stderr
                mut.execute('UPDATE node SET data=?,name=? WHERE id=?',(saved,'repairedLocal',node_id));mut.commit()
                assert batch().returncode==0 and facts(pinned)==old
            return dict(cli_sha256=sha(cli),probe_sha256=sha(probe),control_sha256=sha(Path(__file__)),
                real_owner_exit=owner.returncode,blocked_writer_exit=busy.returncode,writer_released_without_unlink=True,
                retained_source_rows=0,local_before=names(old),while_linked=names(mid),local_after=names(new),
                revisions=[s['revision'][0][1] for s in (old,mid,new)],linked_read_exit=denied.returncode,
                fresh_graph_equals_repaired=True,old_reader_preserved=True,
                optional_metadata_lookup_exit=good.returncode,authoritative_mismatch_exit=damaged.returncode,
                authority_valid_after_restore=True)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('cli','probe','out'):p.add_argument('--'+n,type=Path,required=True)
    opt=p.parse_args();d=measure(opt.cli.resolve(),opt.probe.resolve());opt.out.write_text(json.dumps(d,indent=2)+'\n');print(json.dumps(d))
