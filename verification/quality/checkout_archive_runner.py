"""Owned exact original checkout replay against the held archive CLI."""
import hashlib
import re
import tempfile
from pathlib import Path
import checkout_archive_lane as lane
import checkout_archive_profiles as CP
import library_probe as L
def run(up,exe,rows,profile):
    spec=CP.profiles()[profile]
    p=lane.base.pinned_tests(up,lane.base.PIN,tuple(spec['sources']))
    keys={(r['file'],r['title']) for r in rows}
    if len(keys)!=len(rows):raise ValueError('repeated checkout identity')
    pattern='^(?:'+'|'.join(re.escape(r['title']) for r in rows)+')$'
    with tempfile.TemporaryDirectory() as work:
        root=Path(work);subject=root/'codeweave'
        digest=L.held_digest(exe,L.PROBE_LIMIT)
        L.copy_held(exe,subject,L.PROBE_LIMIT,digest);subject.chmod(0o700)
        a=lane.lane(root,up,subject,False,p,pattern=pattern,expected=rows,profile=profile)
        b=lane.lane(root,up,subject,True,p,pattern=pattern,expected=rows,profile=profile)
        if set(a)!=keys or set(b)!=keys or lane.base.pinned_tests(up,lane.base.PIN,tuple(spec['sources']))!=p or L.held_digest(subject,L.PROBE_LIMIT)!=digest:
            raise ValueError('changed checkout source/subject selection')
        built={}
        if spec.get('requires_reference_build'):
            built={'package_sha256':hashlib.sha256((up/'package.json').read_bytes()).hexdigest(),
                   'reference_launcher_sha256':hashlib.sha256((up/'dist/bin/codegraph.js').read_bytes()).hexdigest()}
        return {'upstream':lane.base.PIN,**built,'binary_sha256':digest,'source_sha256':{k:hashlib.sha256(v).hexdigest() for k,v in p.items()},
            'scope':spec['scope'],'cases':[dict(**r,reference=a[r['file'],r['title']],rust=b[r['file'],r['title']]) for r in rows]}
