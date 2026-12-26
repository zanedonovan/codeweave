"""Fresh literal import-catalog bodies on one held indexer example."""
import hashlib,importlib.util,re,tempfile
import library_probe as L
import import_catalog_profiles as S
from pathlib import Path
HERE=Path(__file__).resolve().parent; V=HERE.parent
spec=importlib.util.spec_from_file_location('import_catalog_lane',V/'portable_bodies/run.py')
lane=importlib.util.module_from_spec(spec);spec.loader.exec_module(lane)
def run(up,probe,rows,profile):
    p0=S.profiles()[profile]
    p=lane.pinned_tests(up,lane.PIN,tuple(p0['sources']))
    keys={(r['file'],r['title']) for r in rows}
    if len(keys)!=len(rows): raise ValueError('repeated import catalog identity')
    pattern='^(?:'+'|'.join(re.escape(r['title']) for r in rows)+')$'
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);subject=base/'import-catalog-probe';L.copy_held(probe,subject,L.PROBE_LIMIT,L.held_digest(probe,L.PROBE_LIMIT));subject.chmod(0o700)
        opts=dict(pattern=pattern,expected_count=len(rows),require_assertions=True,adapter_path=HERE/'import_catalog_adapter.mjs',alias_names=p0['aliases'],deny_source_fallback=True)
        a=lane.lane(base,up,subject,False,p,**opts);b=lane.lane(base,up,subject,True,p,**opts)
        if set(a)!=keys or set(b)!=keys or lane.pinned_tests(up,lane.PIN,tuple(p0['sources']))!=p:raise ValueError('changed import catalog selection')
        return {'upstream':lane.PIN,'probe_sha256':lane.digest(subject),'source_sha256':{k:hashlib.sha256(v).hexdigest() for k,v in p.items()},'scope':S.SCOPE,'cases':[dict(**r,reference=a[r['file'],r['title']],rust=b[r['file'],r['title']]) for r in rows]}
