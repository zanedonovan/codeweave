"""Actual defensive admission counterexamples on owned candidate fixtures."""
from pathlib import Path
import argparse,contextlib,json,sqlite3,tempfile
from baseline import REPO,PEER,checkout,cli_call,connect,digest,rows_for_peer
from controls import logical,raw_cli


def measure(cli):
    with tempfile.TemporaryDirectory(prefix='cw31-repair-admit-') as name:
        t=Path(name).resolve(strict=True);home=t/'home';home.mkdir();root=checkout(t/'checkout');peer=checkout(t/'peer');db=t/'graph.sqlite'
        first=cli_call(cli,db,REPO,home,'index',root);cli_call(cli,db,PEER,home,'index',peer,'--store-source');rev=first['revision']
        def args(repo=REPO,revision=rev,db=db):return ['--db',db,'--repo',repo,'repair-derived',root,'--at-revision',revision,'--yes']
        with contextlib.closing(connect(db)) as c: original=logical(c,REPO);sibling=rows_for_peer(c)
        checked=[]
        def denied(label,argv=None,extra=None):
            with contextlib.closing(connect(db)) as c:before=logical(c,REPO);assert rows_for_peer(c)==sibling
            r=raw_cli(cli,home,argv or args(),extra);assert r.returncode!=0 and str(t)not in r.stderr,label
            with contextlib.closing(connect(db)) as c:assert logical(c,REPO)==before and rows_for_peer(c)==sibling,label
            checked.append(label)
        denied('private_home_root',extra={'HOME':str(root)})
        cli_call(cli,db,REPO,home,'setup','--create-repo','unindexed')
        with contextlib.closing(connect(db)) as c:marker=c.execute("SELECT revision FROM repo WHERE id='unindexed'").fetchone()[0];assert marker.startswith('cg-unindexed:')
        denied('unindexed_marker',args(repo='unindexed',revision=marker))
        with contextlib.closing(connect(db)) as c:
            raw=c.execute('SELECT data FROM derivation_evidence WHERE repo=?',(REPO,)).fetchone()[0];scan=c.execute('SELECT * FROM publication_scan WHERE repo=?',(REPO,)).fetchone();manifest=c.execute('SELECT data FROM file WHERE repo=? AND path=?',(REPO,'api.ts')).fetchone()[0];sid=c.execute('SELECT sid FROM node WHERE repo=? LIMIT 1',(REPO,)).fetchone()[0]
        for label,replacement in [('old_derivation_marker',json.dumps({**json.loads(raw),'version':'old-unsupported-epoch'},sort_keys=True,separators=(',',':'))),('malformed_derivation','{')]:
            with contextlib.closing(connect(db)) as c:c.execute('UPDATE derivation_evidence SET data=? WHERE repo=?',(replacement,REPO));c.commit()
            denied(label)
            with contextlib.closing(connect(db)) as c:c.execute('UPDATE derivation_evidence SET data=? WHERE repo=?',(raw,REPO));c.commit()
        with contextlib.closing(connect(db)) as c:c.execute('DELETE FROM derivation_evidence WHERE repo=?',(REPO,));c.commit()
        denied('missing_current_proof')
        with contextlib.closing(connect(db)) as c:c.execute('INSERT INTO derivation_evidence VALUES(?,?)',(REPO,raw));c.execute('DELETE FROM publication_scan WHERE repo=?',(REPO,));c.commit()
        denied('missing_full_scan_receipt')
        with contextlib.closing(connect(db)) as c:c.execute('INSERT INTO publication_scan VALUES(?,?,?)',scan);c.commit()
        for label,replacement in [('manifest_identity_mismatch',json.dumps({**json.loads(manifest),'path':'wrong.ts'})),('manifest_budget',manifest+' '*1_100_000),('manifest_malformed','{')]:
            with contextlib.closing(connect(db)) as c:c.execute('UPDATE file SET data=? WHERE repo=? AND path=?',(replacement,REPO,'api.ts'));c.commit()
            denied(label)
            with contextlib.closing(connect(db)) as c:c.execute('UPDATE file SET data=? WHERE repo=? AND path=?',(manifest,REPO,'api.ts'));c.commit()
        with contextlib.closing(connect(db)) as c:c.execute('UPDATE node SET scip=? WHERE sid=?',('scip-typescript npm fixture 1 marker',sid));c.commit()
        denied('compiler_owned_column')
        with contextlib.closing(connect(db)) as c:c.execute('UPDATE node SET scip=NULL WHERE sid=?',(sid,));c.execute('UPDATE file SET source=? WHERE repo=? AND path=?',('synthetic retained marker',REPO,'api.ts'));c.commit()
        denied('retention_column')
        with contextlib.closing(connect(db)) as c:c.execute('UPDATE file SET source=NULL WHERE repo=? AND path=?',(REPO,'api.ts'));c.commit();assert logical(c,REPO)==original
        alien=t/'foreign.sqlite'
        with contextlib.closing(sqlite3.connect(alien)) as c:c.execute('CREATE TABLE untouched(x TEXT)');c.execute("INSERT INTO untouched VALUES('fixture')");c.commit()
        sha=digest(alien);denied('foreign_archive_no_lease',args(db=alien));assert digest(alien)==sha and not (t/'foreign.sqlite.writer.lock').exists()
        good=raw_cli(cli,home,args());assert good.returncode==0 and json.loads(good.stdout)['repaired'] is True
        with contextlib.closing(connect(db)) as c:assert logical(c,REPO)==original and rows_for_peer(c)==sibling
        return {'cli_sha256':digest(cli),'driver_sha256':digest(Path(__file__)),'controls':checked,'positive_after_all_restorations':True,'scope':'Actual independent admission refusals using temporary synthetic SQLite/source only. Old-epoch marker is a fixture corruption check, not an actual prior-version upgrade. No native raw original pairs.'}

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--cli',type=Path,required=True);p.add_argument('--out',type=Path,required=True);a=p.parse_args();d=measure(a.cli.resolve(strict=True));
    with a.out.open('x')as f:json.dump(d,f,indent=2);f.write('\n')
    print(len(d['controls']),'actual admission refusals + restored positive')
