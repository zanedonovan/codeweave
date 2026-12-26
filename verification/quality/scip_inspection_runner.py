"""Run unchanged pinned SCIP bodies on the same-attempt archive and SCIP probe."""
import hashlib
import re
import tempfile
from pathlib import Path
import scip_inspection_lane as lane
import scip_inspection_profiles as SP
import library_probe as L
def run(up,exe,rows,profile,scip_exe):
    spec=SP.profiles()[profile]
    p=lane.base.pinned_tests(up,lane.base.PIN,tuple(spec['sources']))
    keys={(r['file'],r['title']) for r in rows}
    if len(keys)!=len(rows):raise ValueError('duplicate SCIP inspection identity')
    pattern='^(?:'+'|'.join(re.escape(r['title']) for r in rows)+')$'
    with tempfile.TemporaryDirectory() as work:
        root=Path(work);subject=root/'codeweave';probe=root/'scip-inspection-probe'
        binary_hash=L.held_digest(exe,L.PROBE_LIMIT);scip_hash=L.held_digest(scip_exe,L.PROBE_LIMIT)
        if binary_hash==scip_hash:raise ValueError('SCIP inspection subjects are not distinct')
        L.copy_held(exe,subject,L.PROBE_LIMIT,binary_hash);subject.chmod(0o700)
        L.copy_held(scip_exe,probe,L.PROBE_LIMIT,scip_hash);probe.chmod(0o700)
        a=lane.lane(root,up,subject,False,p,pattern=pattern,expected=rows,profile=profile)
        b=lane.lane(root,up,subject,True,p,pattern=pattern,expected=rows,profile=profile,probe=probe)
        if (set(a)!=keys or set(b)!=keys or lane.base.pinned_tests(up,lane.base.PIN,tuple(spec['sources']))!=p
                or L.held_digest(subject,L.PROBE_LIMIT)!=binary_hash or L.held_digest(probe,L.PROBE_LIMIT)!=scip_hash):
            raise ValueError('changed SCIP inspection source/subject selection')
        return {'upstream':lane.base.PIN,'binary_sha256':binary_hash,'scip_probe_sha256':scip_hash,
            'source_sha256':{k:hashlib.sha256(v).hexdigest() for k,v in p.items()},'scope':SP.SCOPE,
            'cases':[dict(**r,reference=a[r['file'],r['title']],rust=b[r['file'],r['title']]) for r in rows]}
