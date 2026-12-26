"""Replay pinned original task-context assertions on the held archive CLI."""
import hashlib
import re
import shutil
import tempfile
from pathlib import Path
import context_archive_lane as lane
from context_archive_profiles import profiles,SCOPE,RETAINED_SCOPE

def run(up,exe,rows,profile,mode='default'):
    if mode not in ('default','retained'):raise ValueError('invalid context diagnostic mode')
    spec=profiles()[profile]
    p=lane.base.pinned_tests(up,lane.base.PIN,tuple(spec['sources']))
    keys={(r['file'],r['title']) for r in rows}
    if len(keys)!=len(rows):raise ValueError('repeated context identity')
    pattern='^(?:'+'|'.join(re.escape(r['title']) for r in rows)+')$'
    with tempfile.TemporaryDirectory() as work:
        root=Path(work);subject=root/'codeweave'
        shutil.copyfile(exe,subject);subject.chmod(0o700)
        identity=lane.base.digest(subject)
        if identity!=lane.base.digest(exe):raise ValueError('wrong copied archive member')
        a=lane.lane(root,up,subject,False,p,pattern=pattern,expected=rows,mode=mode)
        b=lane.lane(root,up,subject,True,p,pattern=pattern,expected=rows,mode=mode)
        if set(a)!=keys or set(b)!=keys or lane.base.pinned_tests(up,lane.base.PIN,tuple(spec['sources']))!=p or lane.base.digest(subject)!=identity:
            raise ValueError('changed context source/subject selection')
        return {'upstream':lane.base.PIN,'binary_sha256':identity,'source_sha256':{k:hashlib.sha256(v).hexdigest() for k,v in p.items()},
            'scope':SCOPE if mode=='default' else RETAINED_SCOPE,'context_retention':mode,
            'cases':[dict(**r,reference=a[r['file'],r['title']],rust=b[r['file'],r['title']]) for r in rows]}
