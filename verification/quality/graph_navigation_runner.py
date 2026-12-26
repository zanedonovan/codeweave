"""Run unchanged pinned graph bodies on the same-attempt archive and graph probe."""
import hashlib
import re
import tempfile
from pathlib import Path
import graph_navigation_lane as lane
import graph_navigation_profiles as GP
import library_probe as L
def run(up,exe,rows,profile,graph_exe):
    spec=GP.profiles()[profile]
    p=lane.base.pinned_tests(up,lane.base.PIN,tuple(spec['sources']))
    keys={(r['file'],r['title']) for r in rows}
    if len(keys)!=len(rows):raise ValueError('duplicate mixed graph identity')
    pattern='^(?:'+'|'.join(re.escape(r['title']) for r in rows)+')$'
    with tempfile.TemporaryDirectory() as work:
        root=Path(work);subject=root/'codeweave';graph=root/'graph-query-probe'
        binary_hash=L.held_digest(exe,L.PROBE_LIMIT);graph_hash=L.held_digest(graph_exe,L.PROBE_LIMIT)
        if binary_hash==graph_hash:raise ValueError('mixed graph subjects are not distinct')
        L.copy_held(exe,subject,L.PROBE_LIMIT,binary_hash);subject.chmod(0o700)
        L.copy_held(graph_exe,graph,L.PROBE_LIMIT,graph_hash);graph.chmod(0o700)
        a=lane.lane(root,up,subject,False,p,pattern=pattern,expected=rows)
        b=lane.lane(root,up,subject,True,p,pattern=pattern,expected=rows,probe=graph)
        if (set(a)!=keys or set(b)!=keys or lane.base.pinned_tests(up,lane.base.PIN,tuple(spec['sources']))!=p
                or L.held_digest(subject,L.PROBE_LIMIT)!=binary_hash or L.held_digest(graph,L.PROBE_LIMIT)!=graph_hash):
            raise ValueError('changed mixed graph source/subject selection')
        return {'upstream':lane.base.PIN,'binary_sha256':binary_hash,'graph_probe_sha256':graph_hash,
            'source_sha256':{k:hashlib.sha256(v).hexdigest() for k,v in p.items()},'scope':GP.SCOPE,
            'cases':[dict(**r,reference=a[r['file'],r['title']],rust=b[r['file'],r['title']]) for r in rows]}
