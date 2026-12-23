"""Fresh release-local sync/workspace shard. Never accepts an externally supplied results path."""
import hashlib,json,subprocess,sys,tempfile
from pathlib import Path
import whole_body as Q
HERE=Path(__file__).resolve().parent
RUN=HERE.parent/'sync_workspace/run.py'
ADAPTER=RUN.with_name('adapter.mjs')
DRIVERS=[RUN,ADAPTER,HERE.parent/'portable_bodies/run.py',HERE.parent/'extended_bodies/select.cjs']
SOURCES={'sync':'70887940df90f96ed3266c901cf7964fc7d7bade3e269c4a0dfcc93b82ab6745','multi-repo-workspace':'ec40b0aa63774e60f6a62ee2e471ac24c1d3989593bf0c80b74ccdf5334f77d3'}
MANIFEST='c9faaf313586f9eb06d09f7cbdc73f59cb6647e546d49522da78c42007d1c4cc'
def drivers():return {str(p.relative_to(HERE.parent)):Q.digest(p) for p in DRIVERS}
def validate(bundle,*,stamp,member,sites,other):
    Q.need(bundle['stamp']==stamp and bundle['member']==member,'stale run, retry, candidate or archive')
    d=bundle['report']; rows=d['cases']; sha=member['member_sha256']
    Q.need(d['binary_sha256']==sha and d['upstream']==Q.PIN and d['profile']=='sync-workspace' and d['transport_sha256']==drivers(),'shard binary, reference or driver mismatch')
    Q.need(d['inputs_sha256']==SOURCES and d['total']==len(rows)==47 and d['manifest_sha256']==MANIFEST,'wrong source or subset')
    entries=[];pairs={}
    for r in rows:
        k=('__tests__/'+r['file'],r['line'])
        Q.need(k not in other and k not in pairs and k in sites,'repeated, overlapping or unknown source site')
        s=sites[k]; Q.need(s['source_sha256']==SOURCES.get(r['file'].removesuffix('.test.ts')) and s['full_title']==r['title'] and type(r['expect_sites']) is int and r['expect_sites']>0,'wrong source, title or assertion count')
        entries.append({x:r[x] for x in ('file','line','title','expect_sites')})
        for lane in ['reference','rust']:Q.need(r[lane]=={'status':'passed','phase':'assertions_passed'},'incomplete/failed/unasserted sync or workspace case')
        pairs[k]={'profile':'sync-workspace-archive','reference':'passed','native_raw':'passed','runtime_title':r['title']}
    encoded=json.dumps(sorted(entries,key=lambda r:(r['file'],r['title'])),sort_keys=True,separators=(',',':')).encode()
    Q.need(hashlib.sha256(encoded).hexdigest()==MANIFEST and d['native_passed']==d['reference_passed']==47 and bundle['exit']==0,'unrecognized case selection or driver failure')
    return pairs
def measure(up,exe,member,stamp):
    Q.need(Q.digest(exe)==member['member_sha256'],'wrong executable for fresh shard')
    with tempfile.TemporaryDirectory() as tmp:
        evidence=Path(tmp)/'new.json'
        r=subprocess.run([sys.executable,'-B',RUN,'--upstream',up,'--binary',exe,'--out',evidence,'--strict'],timeout=600)
        Q.need(evidence.is_file() and not evidence.is_symlink() and Q.digest(exe)==member['member_sha256'],'missing new result or changed binary')
        data=json.loads(evidence.read_text())
    return {'stamp':stamp,'member':member,'exit':r.returncode,'report':data}
