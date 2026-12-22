#!/usr/bin/env python3
"""Check a prior Codeweave DB can be upgraded without touching checkout contents."""
import argparse,hashlib,json,sqlite3,subprocess,tempfile
from pathlib import Path
def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('previous','binary','out'):p.add_argument('--'+n,type=Path,required=True)
    a=p.parse_args();old=a.previous.resolve();new=a.binary.resolve();hs=[digest(old),digest(new)]
    with tempfile.TemporaryDirectory() as work:
        d=Path(work);root=d/'src';root.mkdir();db=d/'graph.sqlite'
        for name,src in [('Source','public interface Source { int read(); }'),('FileSource','public class FileSource implements Source { public int read(){ return 1; } }')]:
            (root/(name+'.java')).write_text(src+'\n')
        def cli(exe,*ops):return json.loads(subprocess.check_output([exe,'--repo','r','--db',db,'--json',*ops]))
        prev=cli(old,'index',root)
        def has_table():
            with sqlite3.connect(f'file:{db}?mode=ro',uri=True) as c:
                return c.execute("SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name='virtual_site')").fetchone()[0]
        if has_table():raise ValueError('baseline must predate sidecar')
        with sqlite3.connect(f'file:{db}?mode=ro',uri=True) as c:
            (src,)=c.execute("SELECT id FROM node WHERE path='Source.java' AND name='read' AND kind='method'").fetchone()
        def graph():
            q=cli(new,'callees',src)
            if q['truncated']:raise ValueError('incomplete evidence')
            return [e for e in q['edges'] if e.get('semantics')=='possible-virtual']
        if graph() or has_table():raise AssertionError('read-only touched legacy archive or fabricated candidate')
        applied=cli(new,'sync',root)
        if not applied['published'] or applied['revision']==prev['revision'] or any(applied['sourceChanges'][k] for k in ['added','modified','removed']):raise AssertionError(applied)
        first=graph()
        if len(first)!=1 or first[0]['kind']!='calls' or first[0]['provenance']!='heuristic':raise AssertionError(first)
        warm=cli(new,'sync',root)
        if warm['published'] or warm['revision']!=applied['revision'] or warm['reused']!=2 or graph()!=first:raise AssertionError(warm)
        if hs!=[digest(old),digest(new)]:raise ValueError('mutable subject')
        result={'previous_binary_sha256':hs[0],'new_binary_sha256':hs[1],'verification_sha256':digest(Path(__file__)),
          'previous_revision':prev['revision'],'reconciled_revision':applied['revision'],'source_changes':applied['sourceChanges'],
          'raw_extracted_on_upgrade':applied['extracted'],'subsequent_warm_reused':warm['reused'],'subsequent_warm_published':warm['published'],'candidate':first[0]}
        a.out.write_text(json.dumps(result,indent=2)+'\n');print(hs[0][:10],hs[1][:10],applied['extracted'],warm['reused'])
if __name__=='__main__':main()
