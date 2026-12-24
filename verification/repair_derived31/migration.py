"""Actual previous-epoch refusal and separately seeded current repair.

Execute only after immutable integrated candidate is available. The old
archive is a disposable synthetic fixture, not a user archive.
"""
from pathlib import Path
import argparse,contextlib,json,tempfile
from baseline import REPO,checkout,cli_call,connect,damage,calls,orphan_refs,digest
from controls import logical,raw_cli


def measure(prior,current):
    with tempfile.TemporaryDirectory(prefix='cw31-repair-migration-')as name:
        t=Path(name).resolve(strict=True);home=t/'home';home.mkdir();root=checkout(t/'checkout');db=t/'old.sqlite';fresh=t/'current.sqlite'
        old=cli_call(prior,db,REPO,home,'index',root);assert old['published'];rev=old['revision']
        with contextlib.closing(connect(db))as c:
            version=json.loads(c.execute('SELECT data FROM derivation_evidence WHERE repo=?',(REPO,)).fetchone()[0])['version'];assert version.endswith('.73')
            good=calls(c,REPO);assert len(set(good))==len(good)==5;damage(c,REPO,good);before=logical(c,REPO)
        denied=raw_cli(current,home,['--db',db,'--repo',REPO,'repair-derived',root,'--at-revision',rev,'--yes']);assert denied.returncode!=0 and str(t)not in denied.stderr
        with contextlib.closing(connect(db))as c:assert logical(c,REPO)==before and orphan_refs(c,REPO)==33000
        # No implicit repair or version migration. Separately seed an actual
        # current-epoch ordinary publication; execute the same-revision repair.
        new=cli_call(current,fresh,REPO,home,'index',root);assert new['published']and new['revision']!=rev
        with contextlib.closing(connect(fresh))as c:
            new_version=json.loads(c.execute('SELECT data FROM derivation_evidence WHERE repo=?',(REPO,)).fetchone()[0])['version'];assert new_version!=version
            exact=logical(c,REPO);initial=calls(c,REPO);assert len(set(initial))==len(initial)==5;damage(c,REPO,initial)
        restored=cli_call(current,fresh,REPO,home,'repair-derived',root,'--at-revision',new['revision'],'--yes');assert restored['repaired']and restored['revision']==new['revision']
        with contextlib.closing(connect(fresh))as c:assert logical(c,REPO)==exact and calls(c,REPO)==initial and orphan_refs(c,REPO)==0
        return {'previous_cli_sha256':digest(prior),'current_cli_sha256':digest(current),'driver_sha256':digest(Path(__file__)),'previous_epoch':version,'current_epoch':new_version,'previous_revision':rev,'current_revision':new['revision'],'actual_old_epoch_repair_exit':denied.returncode,'old_damaged_archive_unchanged':True,'current_same_revision_repaired':True,'current_normal_fresh_graph_equal':True,'scope':'Actual previous-epoch refusal, separately seeded immutable current candidate and same-source-revision reconstruction on disposable fixtures; no implicit upgrade/repair or native raw case credit.'}

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--previous',type=Path,required=True);p.add_argument('--current',type=Path,required=True);p.add_argument('--out',type=Path,required=True);a=p.parse_args();d=measure(a.previous.resolve(strict=True),a.current.resolve(strict=True));
    with a.out.open('x')as f:json.dump(d,f,indent=2);f.write('\n')
    print('Actual older epoch refused; independently current ordinary repair proved')
