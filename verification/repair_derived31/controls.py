"""Actual authorized repair command against owned synthetic archives only."""
from pathlib import Path
import argparse
import contextlib
import fcntl
import json
import os
import sqlite3
import subprocess
import tempfile
from baseline import SOURCES, REPO, PEER, calls, checkout, cli_call, connect, damage, digest, orphan_refs, rows_for_peer


def logical(c, repo):
    out = {}
    fields = {'repo':'id,revision','node':'repo,id,path,name,qname,kind,language,start_line,end_line,scip,data'}
    for table in ('repo','file','node','edge','ref','raw_cache','provenance','derivation_evidence','publication_scan','virtual_site','contract_site','redux_dispatch_site','direct_call_site','event_bus_site','qualified_call_publication','text_map','project_rank_hint'):
        table_exists=c.execute("SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?",(table,)).fetchone()
        if not table_exists:
            assert table=='project_rank_hint';out[table]=[];continue
        scope='id' if table=='repo' else 'repo'
        out[table]=sorted(c.execute(f"SELECT {fields.get(table,'*')} FROM {table} WHERE {scope}=?",(repo,)).fetchall(),key=repr)
    out['names']=sorted(c.execute("SELECT names.name,names.qname,names.path,names.segments FROM names JOIN node ON node.sid=names.rowid WHERE node.repo=?",(repo,)).fetchall(),key=repr)
    return out


def raw_cli(cli, home, args, extra=None):
    env={k:v for k,v in os.environ.items()if k not in ('SPANNERCG_DB','SPANNERCG_REPO')}
    env.update(HOME=str(home),LLVM_PROFILE_FILE='/dev/null');env.update(extra or {})
    return subprocess.run([cli,*args],env=env,capture_output=True,text=True,timeout=30)


def measure(cli):
    with tempfile.TemporaryDirectory(prefix='cw-repair31-live-') as name:
        base=Path(name).resolve(strict=True);home=base/'home';home.mkdir()
        root=checkout(base/'checkout');peer=checkout(base/'peer');clone=checkout(base/'clone')
        foreign=base/'foreign';foreign.mkdir();(foreign/'own.ts').write_text('export function foreignOnly(): number { return 11; }\n')
        db=base/'graph.sqlite';freshdb=base/'fresh.sqlite'
        indexed=cli_call(cli,db,REPO,home,'index',root);prior=cli_call(cli,db,PEER,home,'index',peer,'--store-source');cli_call(cli,db,'foreign',home,'index',foreign)
        revision=indexed['revision'];assert indexed['published']
        def repair_args(root=root,rev=revision):return ['repair-derived',root,'--at-revision',rev,'--yes']
        def args(repo=REPO,db=db,root=root,rev=revision):return ['--db',db,'--repo',repo,'--json',*repair_args(root,rev)]
        controls={}
        with contextlib.closing(connect(db)) as c:
            initial=calls(c,REPO);assert len(initial)==len(set(initial))==5 and [r[2]for r in initial]==[3,4,5,6,7]
            bad=damage(c,REPO,initial)
            before=logical(c,REPO);peer_before=rows_for_peer(c);foreign_before=logical(c,'foreign')
        def refused(label, argv=None,extra=None,check_unchanged=True):
            r=raw_cli(cli,home,argv or args(),extra);assert r.returncode!=0,(label,r.stdout,r.stderr)
            assert 'repaired' not in r.stdout and str(base) not in r.stderr,label
            if check_unchanged:
                with contextlib.closing(connect(db)) as c:
                    assert logical(c,REPO)==before and rows_for_peer(c)==peer_before and logical(c,'foreign')==foreign_before,label
            controls[label]=True
        refused('wrong_revision',args(rev='cg1-ast:'+'f'*64))
        refused('unknown_repo',args(repo='unknown'))
        refused('confirmation_required',args()[:-1])
        refused('explicit_db_required',['--repo',REPO,'--json',*repair_args()],{'SPANNERCG_DB':str(db)})
        refused('explicit_repo_required',['--db',db,'--json',*repair_args()],{'SPANNERCG_REPO':REPO})
        refused('wrong_checkout_binding',args(root=clone))
        missing=base/'absent.sqlite';refused('no_create',args(db=missing));assert not missing.exists()and not (base/'absent.sqlite.writer.lock').exists()
        refused('retained_peer_refused',args(repo=PEER,root=peer,rev=prior['revision']))
        alias=base/'alias';alias.symlink_to(root,target_is_directory=True);refused('linked_root_refused',args(root=alias));alias.unlink()
        link=base/'linked.sqlite';link.symlink_to(db);refused('linked_archive_refused',args(db=link));link.unlink()
        os.link(db,link);refused('hardlinked_archive_refused',args(db=link));link.unlink()
        with (base/'graph.sqlite.writer.lock').open('rb') as guard:
            fcntl.flock(guard,fcntl.LOCK_EX|fcntl.LOCK_NB);refused('leased_writer_refused')
        original=(root/'api.ts').read_text();(root/'api.ts').write_text(original.replace('7','8'));refused('changed_same_size_source');(root/'api.ts').write_text(original)
        (root/'api.ts').unlink();refused('missing_source');(root/'api.ts').write_text(original)
        (root/'new.ts').write_text('export const newValue=1;\n');refused('new_source');(root/'new.ts').unlink()
        for file in ('spannercg.json','package.json','unexpected.h','module.def','README.md'):
            p=root/file;p.write_text('private fixture body not used by repair');refused('unsupported_'+file);p.unlink()
        outside=base/'outside';outside.write_text('outside private fixture');(root/'unexpected.ts').symlink_to(outside);refused('linked_source_no_authority');(root/'unexpected.ts').unlink()
        os.link(root/'api.ts',base/'file-alias');refused('hardlinked_source_no_authority');(base/'file-alias').unlink()
        with contextlib.closing(connect(db)) as c:
            c.execute("CREATE TRIGGER repair_counterfeit BEFORE DELETE ON repo BEGIN DELETE FROM ref WHERE repo='foreign'; END");c.commit()
        refused('counterfeit_schema_refused')
        with contextlib.closing(connect(db)) as c:
            c.execute('DROP TRIGGER repair_counterfeit');target_id=initial[0][1]
            assert c.execute('SELECT count(*) FROM node WHERE repo=? AND id=?',('foreign',target_id)).fetchone()[0]==0
            c.execute('PRAGMA foreign_keys=OFF');c.execute("INSERT INTO ref(repo,src,kind,line,col) VALUES('foreign',?,'function_ref',12345,0)",(target_id,));c.commit();bad_foreign=logical(c,'foreign')
        refused('cross_owner_peer_refused',check_unchanged=False)
        with contextlib.closing(connect(db)) as c:
            assert logical(c,REPO)==before and rows_for_peer(c)==peer_before and logical(c,'foreign')==bad_foreign
            c.execute("DELETE FROM ref WHERE repo='foreign' AND line=12345");c.commit();assert logical(c,'foreign')==foreign_before
            # Exact optional canonical table may already exist in integrated candidate.
            if not c.execute("SELECT 1 FROM sqlite_schema WHERE type='table' AND name='project_rank_hint'").fetchone():
                c.execute("CREATE TABLE project_rank_hint(repo TEXT PRIMARY KEY NOT NULL REFERENCES repo(id) ON DELETE CASCADE,revision TEXT NOT NULL,go_token TEXT,npm_token TEXT) WITHOUT ROWID")
            c.execute('INSERT INTO project_rank_hint VALUES(?,?,NULL,NULL)',(REPO,revision));c.commit();marked=logical(c,REPO)
        refused('target_rank_marker_refused',check_unchanged=False)
        with contextlib.closing(connect(db)) as c:
            assert logical(c,REPO)==marked and rows_for_peer(c)==peer_before and logical(c,'foreign')==foreign_before
            c.execute('DELETE FROM project_rank_hint WHERE repo=?',(REPO,));c.execute('INSERT INTO project_rank_hint VALUES(?,?,?,NULL)',(PEER,prior['revision'],'example.com/fixture-peer'));c.commit()
            assert logical(c,REPO)==before
        with contextlib.closing(connect(db)) as old:
            old.execute('BEGIN');assert calls(old,REPO)==bad and orphan_refs(old,REPO)==33000
            answer=cli_call(cli,db,REPO,home,*repair_args());assert answer['repaired'] is True and answer['published'] is True and answer['revision']==revision and answer['extracted']==3 and answer['reused']==0
            assert not answer['sourceChanges']['added'] and not answer['sourceChanges']['modified'] and not answer['sourceChanges']['removed']
            assert calls(old,REPO)==bad and orphan_refs(old,REPO)==33000 and logical(old,REPO)==before
            controls['old_reader_retains_damaged_snapshot']=True
            with contextlib.closing(connect(db)) as c:
                assert calls(c,REPO)==initial and orphan_refs(c,REPO)==0
                assert rows_for_peer(c)==peer_before and logical(c,'foreign')==foreign_before
                assert c.execute('SELECT go_token FROM project_rank_hint WHERE repo=?',(PEER,)).fetchone()[0]=='example.com/fixture-peer'
                rebuilt=logical(c,REPO)
                assert all(row[4] is None for row in rebuilt['file']) and rebuilt['text_map']==[]
                # Ref count is actual source-derived, not falsely equated to Node pending rows.
                controls['all_five_real_sites_and_orphans_repaired']=True
                controls['peer_graph_source_fts_provenance_rank_unchanged']=True
            cli_call(cli,freshdb,REPO,home,'index',root)
            with contextlib.closing(connect(freshdb)) as f:assert logical(f,REPO)==rebuilt
            controls['exact_independent_normal_fresh_graph']=True
            again=cli_call(cli,db,REPO,home,*repair_args());assert again['repaired'] is True and again['revision']==revision
            warm=cli_call(cli,db,REPO,home,'sync',root);assert warm['published'] is False and warm['revision']==revision
            with contextlib.closing(connect(db)) as c:assert logical(c,REPO)==rebuilt and rows_for_peer(c)==peer_before
            controls['repeat_repair_logically_idempotent_and_warm_noop']=True
        return {'cli_sha256':digest(cli),'driver_sha256':digest(Path(__file__)),'baseline_driver_sha256':digest(Path(__file__).with_name('baseline.py')),'revision':revision,'controls':controls,'scope':'Actual local CLI and owned synthetic SQLite/fs fixtures. Same-revision repair reconstructs only previously authorized ordinary source; pinned old state and sibling unchanged. No raw upstream body parity credit.'}


def main():
    p=argparse.ArgumentParser();p.add_argument('--cli',type=Path,required=True);p.add_argument('--out',type=Path,required=True);a=p.parse_args();result=measure(a.cli.resolve(strict=True));
    with a.out.open('x') as out:json.dump(result,out,indent=2);out.write('\n')
    print(len(result['controls']),'actual local repair controls')

if __name__=='__main__':main()
