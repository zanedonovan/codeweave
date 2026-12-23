"""Public CLI publisher + lean native local SDK; private/changed markers must never escape."""
import argparse,hashlib,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
def run(cli,probe):
 checks=[]
 def ok(name,condition):
    if not condition:raise AssertionError(name)
    checks.append(name)
 def call(exe,args,fail=False):
    p=subprocess.run([exe,*map(str,args)],capture_output=True,timeout=25)
    if fail:
        if p.returncode==0:raise AssertionError('expected refusal')
        return (p.stdout+p.stderr).decode()
    if p.returncode:raise AssertionError(p.stderr.decode()[-800:])
    return json.loads(p.stdout)
 def sha(path):
    with open(path,'rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
 with tempfile.TemporaryDirectory() as work:
    base=Path(work);root=base/'project';root.mkdir();other=base/'other';other.mkdir();db=base/'store';clean=base/'fresh'
    a='export function ReadHere(){return "FIRST"}\n';b=a.replace('FIRST','LATER')
    p=root/'a.ts';p.write_text(a);(other/'a.ts').write_text(a)
    (root/'key.yaml').write_text('setting: KEEP_CONFIG_VALUE_PRIVATE\n')
    def index(path=db,repo='r',checkout=root,retain=True,sync=False):
        return call(cli,['--db',path,'--repo',repo,'sync' if sync else 'index',checkout]+(['--store-source'] if retain else []))
    def obs(path=db,file='a.ts',checkout=root,repo='r',fail=False):
        return call(probe,['observe',path,repo,file,checkout or '-'],fail)
    first=index();rev=first['revision']
    def state(q,status,origin,text,rev=rev):
        return q==dict(revision=rev,checkout=status,origin=origin,text=text)
    ok('explicit_bound_live_sha256',state(obs(),'matched','verifiedCheckout',a))
    ok('archive_only_not_inspected',state(obs(checkout=None),'notInspected','retained',a))
    ok('foreign_checkout_refused', 'not uniquely bound' in obs(checkout=other,fail=True))
    ok('config_withheld_without_observing_disk',state(obs(file='key.yaml'),'notInspected','withheld',None))
    (root/'never.ts').write_text('OUTSIDE_INDEX_NOT_READ')
    ok('unindexed_name_no_disk',state(obs(file='never.ts'),'notInspected','notIndexed',None));(root/'never.ts').unlink()
    ok('traversal_no_output','OUTSIDE_INDEX_NOT_READ' not in obs(file='../other/a.ts',fail=True))
    st=p.stat();p.write_text(b);os.utime(p,ns=(st.st_atime_ns,st.st_mtime_ns))
    ok('same_size_and_mtime_changed_content',state(obs(),'drifted','retained',a))
    p.unlink();ok('missing_previously_indexed',state(obs(),'absent','retained',a))
    outside=base/'outside';outside.write_text('MARK_PRIVATE_EXTERNAL')
    p.symlink_to(outside);err=obs(fail=True);ok('symlink_refuses_even_if_retained','MARK_PRIVATE_EXTERNAL' not in err and a not in err);p.unlink()
    os.link(outside,p);err=obs(fail=True);ok('hardlink_refuses_even_if_retained','MARK_PRIVATE_EXTERNAL' not in err and 'multiply linked' in err);p.unlink()
    p.write_bytes(b'T'*(4*1024*1024+1));ok('overbudget_file_no_fallback','bounded regular file' in obs(fail=True));p.write_text(b)
    pinned=sqlite3.connect(db);pinned.execute('BEGIN');observe_graph=lambda c:c.execute("select revision,path,source from repo inner join file on repo=id where id='r' order by path").fetchall()
    before=observe_graph(pinned);changed=index(sync=True);v=changed['revision'];fresh=index(clean);ok('warm_revision_matches_fresh',v==fresh['revision'] and v!=rev)
    ok('old_read_transaction_still_pinned',before==observe_graph(pinned) and before[0][2]==a)
    ok('fresh_sdk_after_publish',state(obs(),'matched','verifiedCheckout',b,v) and obs()==obs(path=clean))
    no=index(retain=False);newrev=no['revision'];p.write_text(a)
    ok('drifted_unretained_never_returns_either_body',state(obs(),'drifted','unavailable',None,newrev))
    ok('revoked_archive_only_is_empty',state(obs(checkout=None),'notInspected','unavailable',None,newrev))
    pinned.close()
    # Actual native optimizing/clearing writer with a second repository, authorized via fixture-only fixed command.
    second=index(repo='other',checkout=other);conn=sqlite3.connect(db);conn.execute('BEGIN')
    active=lambda c:c.execute('select id,revision from repo order by id').fetchall()
    old=active(conn);writer=sqlite3.connect(db)
    writer.execute("CREATE TRIGGER test_stop_clear BEFORE DELETE ON repo WHEN OLD.id='r' BEGIN SELECT RAISE(ABORT,'controlled-fault'); END");writer.commit()
    def writer_ops(ops):
        p=subprocess.run([probe,'initialize',db],input=('\n'.join(json.dumps([op])for op in ops)+'\nclose\n').encode(),capture_output=True,timeout=20)
        assert p.returncode==0,p.stderr.decode()[-1200:]
        x=list(map(json.loads,p.stdout.splitlines()));assert len(x)==len(ops)+1 and x[0]['backend']=='rusqlite';return x[1:]
    a1,a2=writer_ops(['optimize','clear'])
    ok('optimize_completed_and_real_delete_aborted',a1=={'ok':True,'value':None} and not a2['ok'] and 'controlled-fault' in a2['error'])
    ok('failed_drop_changes_no_scope',active(conn)==old==active(writer))
    writer.execute('DROP TRIGGER test_stop_clear');writer.commit()
    ok('scoped_clear_after_repair',writer_ops(['clear'])==[{'ok':True,'value':True}] and active(writer)==[('other',second['revision'])] and active(conn)==old)
    writer.close();conn.close()
    missing=base/'never.sqlite';p=subprocess.run([probe,'read',missing],input=b'close\n',capture_output=True,timeout=5)
    ok('missing_archive_never_created',not missing.exists() and p.returncode==0 and 'error' in json.loads(p.stdout))
 return dict(cli_sha256=sha(cli),probe_sha256=sha(probe),controls_sha256=sha(__file__),checks=checks)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for field in ('cli','probe','out'):p.add_argument('--'+field,required=True,type=Path)
 a=p.parse_args();d=run(a.cli.resolve(),a.probe.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n');print(len(d['checks']),'passed')
