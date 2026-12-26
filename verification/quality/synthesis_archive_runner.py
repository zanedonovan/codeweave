"""Replay selected source-indexed synthesis bodies on held packaged CLI."""
import hashlib,importlib.util,re,tempfile,shutil
from pathlib import Path
from synthesis_archive_profiles import profiles
HERE=Path(__file__).resolve().parent; V=HERE.parent
spec=importlib.util.spec_from_file_location('synthesis_archive_lane',V/'portable_bodies/run.py')
lane=importlib.util.module_from_spec(spec);spec.loader.exec_module(lane)
def run(up,exe,rows,profile):
    profile_spec=profiles()[profile]
    p=lane.pinned_tests(up,lane.PIN,tuple(profile_spec['sources']))
    keys={(r['file'],r['title']) for r in rows}
    if len(keys)!=len(rows): raise ValueError('repeated synthesis archive identity')
    pattern='^(?:'+'|'.join(re.escape(r['title']) for r in rows)+')$'
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);subject=base/'codeweave'
        shutil.copyfile(exe,subject);subject.chmod(0o700)
        if lane.digest(subject)!=lane.digest(exe):raise ValueError('wrong copied archive member')
        opts=dict(pattern=pattern,expected_count=len(rows),require_assertions=True,adapter_path=HERE/'synthesis_archive_adapter.mjs',support_modules={'graph-base.mjs':HERE/'graph_archive_adapter.mjs','resolution-base.mjs':V/'resolution_bodies/adapter.mjs','synthesis-contract.json':HERE/'synthesis_archive_contract.json'},alias_names=profile_spec['aliases'],deny_source_fallback=True)
        a=lane.lane(base,up,subject,False,p,**opts);b=lane.lane(base,up,subject,True,p,**opts)
        if set(a)!=keys or set(b)!=keys or lane.pinned_tests(up,lane.PIN,tuple(profile_spec['sources']))!=p:raise ValueError('changed synthesis archive selection')
        return {'upstream':lane.PIN,'binary_sha256':lane.digest(subject),'source_sha256':{k:hashlib.sha256(v).hexdigest() for k,v in p.items()},'scope':'archive-cli; source-driven project graph navigation (not library probe)', 'cases':[dict(**r,reference=a[r['file'],r['title']],rust=b[r['file'],r['title']]) for r in rows]}
