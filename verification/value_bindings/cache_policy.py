#!/usr/bin/env python3
"""Check derivation policy with real isolated CLI processes; cache and published facts are distinct."""
import argparse,hashlib,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
def run(exe):
    env={k:v for k,v in os.environ.items() if k not in ('SPANNERCG_VALUE_REFS','CODEWEAVE_VALUE_REFS')}
    with tempfile.TemporaryDirectory() as w:
        checkout=Path(w)/'src';checkout.mkdir();db=Path(w)/'index.sqlite'
        (checkout/'demo.ts').write_text('export const TABLE_CONFIG = { rows: 10 };\nexport function read() { return TABLE_CONFIG.rows; }\n')
        def cli(*args,extra=None):
            return subprocess.run([exe,'--repo','r','--db',db,*args],text=True,capture_output=True,env={**env,**(extra or {})},timeout=30)
        def rows(table):
            with sqlite3.connect(db) as cx:
                (record,)=cx.execute('SELECT data FROM '+table+" WHERE repo='r'").fetchall(); g=json.loads(record[0]);assert g.get('source') is None
                return [(e['source'],e['target']) for e in g['edges'] if (e.get('metadata') or {}).get('valueRef') is True]
        def index(label,want,extra=None):
            r=cli('index',checkout,extra=extra);assert r.returncode==0,r.stderr
            result=json.loads(r.stdout);pub=rows('file');raw=rows('raw_cache');assert len(pub)==want and len(raw)==1
            return dict(step=label,revision=result['revision'],published=len(pub),raw=len(raw),reused=result['reused'])
        result=[index('default',1)]
        assert cli('sync',checkout,'--path','demo.ts',extra={'CODEWEAVE_VALUE_REFS':'0'}).returncode!=0
        assert rows('file')==rows('raw_cache')
        result.append(index('portable env disabled',0,{'CODEWEAVE_VALUE_REFS':'0'}))
        assert cli('sync',checkout,'--path','demo.ts').returncode!=0 and not rows('file')
        result.append(index('restored',1))
        (checkout/'spannercg.json').write_text('{"valueReferences":false}')
        result.append(index('repository policy disabled',0,{'CODEWEAVE_VALUE_REFS':'1'}))
        (checkout/'spannercg.json').write_text('{"valueReferences":true}')
        result.append(index('legacy env disabled',0,{'SPANNERCG_VALUE_REFS':'0'}))
        result.append(index('restored by both policies',1))
        assert result[0]['revision']==result[2]['revision']
        assert result[0]['revision']!=result[1]['revision'] and all(row['reused']==1 for row in result[1:])
        assert len({r['revision'] for r in result if r['published']==0})==1
    return dict(binary_sha256=hashlib.sha256(exe.read_bytes()).hexdigest(),scope='Isolated CLI processes, one TS source, graph/raw SQLite readback, no source retention; no global test env mutation.',observations=result,checks=['scoped env off rejects before publication','scoped env on cannot enable disabled full-snapshot evidence','raw complete at each step','full changes policy without reparsing'])
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('cli',type=Path);p.add_argument('output',type=Path);a=p.parse_args();d=run(a.cli.resolve());a.output.write_text(json.dumps(d,indent=2)+'\n');print('6 policy transitions verified')
