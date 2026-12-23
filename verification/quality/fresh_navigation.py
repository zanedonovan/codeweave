"""Fresh release-member navigation replay; 19 invocations are 13 distinct declarations."""
import hashlib
import json
import subprocess
import sys
import tempfile
from pathlib import Path
import whole_body as Q

HERE=Path(__file__).resolve().parent
RUN=HERE.parent/'scoped_navigation/original.py'
DRIVERS=[RUN,RUN.with_name('sites.cjs'),RUN.with_name('adapter.mjs'),HERE.parent/'config_navigation/adapter.mjs',HERE.parent/'portable_bodies/run.py']
SOURCES={'mcp-files-path-normalization':'94659a9b39644cfd4c9d2f60f02b786be887a480794463a45c7df4b14a4166d3','same-name-disambiguation':'7b2614764d57831b36f597606c44bec9b81de2a0a9002b4723a8f25c29798e29'}
MANIFEST='f16de129f8ddb61bde8dbd774213c9a9c8da759691b6b055b22aac93b91eeb18'
CONTENTS='63e2ce08451980dae58b4d7d48aabdbd6b1d612b11b1b92ebdf508c983b77d09'
MULTI_TITLE='`treats path=${JSON.stringify(rootish)} as project root`'
MULTI_FILE='__tests__/mcp-files-path-normalization.test.ts'
def digest(v):
    return hashlib.sha256(json.dumps(v,sort_keys=True,separators=(',',':')).encode()).hexdigest()
def drivers():return {str(p.relative_to(HERE.parent)):Q.digest(p) for p in DRIVERS}
def measure(up,exe,member,stamp):
    Q.need(Q.digest(exe)==member['member_sha256'],'navigation member changed before run')
    with tempfile.TemporaryDirectory() as tmp:
        folder=Path(tmp)/'new';r=subprocess.run([sys.executable,'-B',RUN,up,exe,folder],timeout=600)
        receipt=folder/'original.json'
        Q.need(receipt.is_file() and not receipt.is_symlink() and Q.digest(exe)==member['member_sha256'],'missing navigation evidence or changed archive executable')
        data=json.loads(receipt.read_text())
    return {'stamp':stamp,'member':member,'exit':r.returncode,'report':data}
def validate(b,*,stamp,member,sites,other):
    Q.need(b['stamp']==stamp and b['member']==member and b['exit']==0,'navigation attempt, archive member or driver failure')
    d=b['report']
    Q.need(d['upstream']==Q.PIN and d['native_sha256']==member['member_sha256'],'wrong executable, reference or revision')
    Q.need(d['suites_sha256']==SOURCES and d['harness_sha256']==drivers() and d['sdk_transport_sha256']==Q.digest(DRIVERS[3]),'navigation sources/transport differ')
    Q.need(digest(d['fixture_sha256'])==CONTENTS,'captured same-name fixture differs')
    rr=d['cases'];entries=[];groups={}; titles=set()
    Q.need(len(rr)==19,'wrong number of navigation invocations')
    for r in rr:
        filename,line,title=r['file'],r['line'],r['title'];key='__tests__/'+filename,line
        Q.need(key in sites and key not in other and (filename,title) not in titles,'unknown/overlapping/duplicate navigation identity')
        s=sites[key];Q.need(s['source_sha256']==SOURCES.get(filename.removesuffix('.test.ts')) and type(r['expect_sites']) is int and r['expect_sites']>0,'unrecognized suite/empty assertions')
        if key==(MULTI_FILE,70):
            Q.need(s.get('dynamic') is True and s['title']==MULTI_TITLE and 'full_title' not in s,'parameterized source declaration changed')
        else:
            Q.need(s.get('full_title')==title and key not in groups,'navigation title conflict or extra invocation')
        ref,native=r['reference'],r['native']
        Q.need(ref=={'status':'passed'},'original assertion did not pass')
        if native!={'status':'passed'}:
            Q.need(set(native)=={'status','failure'} and native['status']=='failed' and isinstance(native['failure'],str) and native['failure'].startswith('AssertionError:') and key[0]!=MULTI_FILE,'unrecognized fail, skipped required path control or no assertion')
        entries.append({k:r[k] for k in ('file','line','title','expect_sites')})
        groups.setdefault(key,[]).append({'runtime_title':title,'reference':'passed','native_raw':native['status']})
        titles.add((filename,title))
    Q.need(digest(sorted(entries,key=lambda r:(r['file'],r['title'])))==MANIFEST and len(groups)==13 and len(groups[(MULTI_FILE,70)])==7,'navigation rows, case expansion or declaration set changed')
    return {k:{'profile':'scoped-navigation-archive','reference':'passed','native_raw':'passed' if all(r['native_raw']=='passed' for r in g) else 'failed','invocations':sorted(g,key=lambda r:r['runtime_title'])} for k,g in groups.items()}
