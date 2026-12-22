#!/usr/bin/env python3
"""Public code-search differential vs a literal scan, retention boundaries and two real dashboards."""
import argparse,contextlib,html,json,re,secrets,sqlite3,subprocess,tempfile,urllib.error,urllib.parse,urllib.request
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);bin=p.parse_args().binary.resolve()
def cmd(db,repo,*args):
    return json.loads(subprocess.check_output([bin,'--db',db,'--repo',repo,*args],text=True,timeout=30))
def search(db,needle,prefix='',limit=100,repo='repo'):
    return cmd(db,repo,'code-search',needle,'--limit',str(limit),*(['--path',prefix] if prefix else []))
def write_metadata_src(root):
    root.mkdir();(root/'main.py').write_text('def compute():\n    return 17  # boundary-amber-only\n')
def case_source(w):
    d=w/'sources';d.mkdir()
    corpus={};base=['MiXeD-Code', 'ДОКУМЕНТ', 'Straße Licht', 'café', 'ababaaabacab', 'a "QUOTE" test', '100%_real', '!!!', 'Πραγμα', '🙂🟡🙂', 'part.one|two']
    for i in range(72):
        path=f'g{i%4}/file_{i:03}.py';lines=['def ledger_item():','    return 7']
        for j in range(9):lines.append(f'# number {i:03d} • {base[(j*19+i)%len(base)]} • item {j:02d}')
        if i%5==1:lines.append('# '+ 'p'*1000+' long-tail-needle')
        f=d/path;f.parent.mkdir(exist_ok=True,parents=True);text='\n'.join(lines)+'\n';f.write_text(text);corpus[path]=text
    db=w/'shared.sqlite';other=w/'other.sqlite';isolated=w/'metadata';write_metadata_src(isolated)
    cmd(db,'repo','index',d);assert search(db,'Straße')['indexedSourceFiles']==0
    cmd(db,'repo','sync',d,'--store-source');cmd(other,'repo','index',isolated,'--store-source')
    needles=['mixed-CODE','документ','STRASSE','café','aba','"QUOTE"','%_REAL','!!!','πραγμα','🙂🟡🙂','one|two','LONG-tail-needle','nothing-here','Cafe\u0301','straße li','!"!']
    total=0;checks=0
    for prefix in ['','g0','g1/file_001.py','g10']:
        for term in needles:
            expected=[(k,i+1) for k,text in sorted(corpus.items()) if not prefix or k==prefix or k.startswith(prefix+'/') for i,line in enumerate(text.splitlines()) if term.casefold() in line.casefold()]
            v=search(db,term,prefix);got=[(x['file'],x['line']) for x in v['matches']]
            assert got==expected[:100] and v['truncated']==(len(expected)>100),(prefix,term,got,expected)
            for x in v['matches']:
                line=corpus[x['file']].splitlines()[x['line']-1];start,end=x['columnBytes'],x['endColumnBytes']
                original=line.encode()[start:end].decode()
                assert term.casefold() in original.casefold() and original in x['snippet'],(term,original,x)
            total+=len(got);checks+=1
    assert search(db,'mixed-code',limit=2)['truncated']
    # Trigram co-occurrence in the wrong order isn't a true literal match.
    assert not search(db,'abacaba')['matches']
    for bad in ['ab','mixed\ncode']:
        result=subprocess.run([bin,'--db',db,'--repo','repo','code-search',bad],capture_output=True,timeout=10)
        assert result.returncode!=0
    results={'retained_source_files':len(corpus),'reference_scan_cases':checks,'matched_lines_compared_across_cases':total,'literal_coordinates_and_context_match':True,'caller_visible_limits':True,'short_multiline_queries_rejected':True,'no_canonical_unicode_normalization_assumed':True}
    class Endpoint:
        def __init__(self,db,token,proc,url): self.db=db;self.token=token;self.proc=proc;self.url=url
        def page(self,term,token=None):
            qs=urllib.parse.urlencode(dict(repo='repo',q=term,mode='content'))
            headers={'Authorization':'Bearer '+(self.token if token is None else token)}
            r=urllib.request.Request(self.url+'/dashboard?'+qs,headers=headers)
            opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
            with opener.open(r,timeout=10) as resp:body=resp.read().decode()
            return json.loads(html.unescape(re.search(r'<pre>(.*?)</pre>',body,re.S)[1]))
    @contextlib.contextmanager
    def endpoint(db):
        tk=secrets.token_urlsafe(36);path=w/(db.stem+'.token');path.write_text(tk);path.chmod(0o600)
        proc=subprocess.Popen([bin,'--db',db,'--repo','repo','http','--dashboard','--listen','127.0.0.1:0','--token-file',path],stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,text=True)
        try:
            url=re.search(r'(http://127\.0\.0\.1:[0-9]+)/mcp',proc.stderr.readline()).group(1)
            yield Endpoint(db,tk,proc,url)
        finally:
            proc.terminate()
            try:proc.wait(3)
            except subprocess.TimeoutExpired:proc.kill();proc.wait()
    with endpoint(db) as a,endpoint(other) as b:
        assert not a.page('boundary-amber-only')['matches'];assert len(b.page('boundary-amber-only')['matches'])==1
        assert not b.page('long-tail-needle')['matches'] and a.page('long-tail-needle')['matches']
        try:a.page('long-tail-needle',b.token)
        except urllib.error.HTTPError as ex:assert ex.code==401
        else:raise AssertionError('other service token accepted')
        cmd(db,'repo','sync',d)
        empty=a.page('long-tail-needle');assert not empty['matches'] and empty['indexedSourceFiles']==0
        # A graph-content query, not a byte-erasure claim about SQLite WAL/free pages.
        assert not search(db,'LONG-tail-needle')['matches']
        with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as c:
            assert c.execute("select count(*) from file where repo='repo' and source is not null").fetchone()[0]==0
            assert c.execute("select count(*) from text_map where repo='repo'").fetchone()[0]==0
            for (raw,) in c.execute('select data from raw_cache'):
                assert not json.loads(raw).get('source')
        assert b.page('boundary-amber-only')['matches'], 'other DB changed'
    results.update(retention_switch_clears_live_dashboard_results=True,metadata_file_has_no_content_rows=True,raw_cache_has_no_source=True,separate_database_and_bearer_isolation=True,secure_wipe_tested=False)
    return results
with tempfile.TemporaryDirectory() as w:print(json.dumps(case_source(Path(w)),indent=2))
