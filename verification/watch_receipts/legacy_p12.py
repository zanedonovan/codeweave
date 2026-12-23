"""Use the genuine pre-qualifier P12 native writer, not a current DB with tables removed."""
import argparse,hashlib,json,os,sqlite3,subprocess,sys,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent/'quality'))
from public_mcp import session
HISTORICAL='6c67be323be00defc49fbb823341b76646d077ba1674ebe2c6363a01d80deca8'
REV='c4ad7f01c93b1ef50d1aeedd0d7f3847a4278496'
def sha(p):
    with open(p,'rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def run(cli,seed,out):
    subject=sha(cli);checks={};obs={}
    def ck(k,v):
        if k in checks:raise ValueError('duplicate control')
        checks[k]=bool(v)
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w).resolve();old=seed
        if seed.suffix=='.zst':
            old=tmp/'writer';subprocess.run(['zstd','-q','-d',seed,'-o',old],check=True,timeout=60);old.chmod(0o700)
        if sha(old)!=HISTORICAL:raise ValueError('historical seed executable does not match pinned producer')
        db=tmp/'archive.sqlite';env={k:v for k,v in os.environ.items() if not k.startswith(('CODEWEAVE_','SPANNERCG_'))};env.update(HOME=str(tmp/'home'),XDG_CONFIG_HOME=str(tmp/'home/config'),XDG_CACHE_HOME=str(tmp/'home/cache'));(tmp/'home').mkdir();env.setdefault('LLVM_PROFILE_FILE',str(tmp/'p-%m-%p.profraw'))
        oldenv={**env,'LLVM_PROFILE_FILE':'/dev/null'}
        roots={};initial_sources={}
        for repo in ('first','second'):
            root=tmp/repo;root.mkdir();(root/'focal.ts').write_text('export function focal() { return 12; }\n');(root/'feature.test.ts').write_text("import { focal } from './focal';\nexport function verify() { return focal(); }\n");(root/'Splitter.java').write_text('package com.example;\n\nabstract class BaseIter {\n  abstract int separatorStart(int start);\n}\n\npublic class Splitter {\n  public BaseIter make() {\n    return new BaseIter() {\n      @Override\n      int separatorStart(int start) { return start + 1; }\n    };\n  }\n}\n');roots[repo]=root;initial_sources.update({f'{repo}/{p.name}':sha(p) for p in root.iterdir()})
            subprocess.run([old,'--db',db,'--repo',repo,'index',root],env=oldenv,cwd=tmp,capture_output=True,check=True,timeout=70)
        qualified={'virtual_site','contract_site','redux_dispatch_site','qualified_call_publication'}
        def facts():
            with sqlite3.connect(f'{db.as_uri()}?mode=ro',uri=True) as c:
                names={r[0] for r in c.execute('SELECT name FROM sqlite_schema WHERE type=\'table\'')}
                revisions=dict(c.execute('SELECT id,revision FROM repo ORDER BY id'))
                rows=c.execute("SELECT e.repo,src.name,dst.name,e.kind,e.provenance,e.line,e.col FROM edge e JOIN node src ON src.repo=e.repo AND src.id=e.src JOIN node dst ON dst.repo=e.repo AND dst.id=e.dst WHERE src.name='verify' AND dst.name='focal' AND kind='calls'".replace('AND kind=','AND e.kind=')).fetchall()
                return sorted(names&qualified),revisions,sorted(rows)
        initial=facts()
        with sqlite3.connect(f'{db.as_uri()}?mode=ro',uri=True) as inspect:
            ck('actual historical producer schema version four',inspect.execute('PRAGMA user_version').fetchone()==(4,))
            virtual_rows=inspect.execute('SELECT repo,count(*) FROM virtual_site GROUP BY repo ORDER BY repo').fetchall()
            ck('actual old virtual sites in both repositories',len(virtual_rows)==2 and all(n>0 for _,n in virtual_rows))
        ck('actual schema-four old writer virtual_site exists and publication certificate absent',initial[0]==['virtual_site'])
        ck('actual old heuristic rows in both named repos',len(initial[2])==2 and all(r[4]=='heuristic' and r[5]==2 and isinstance(r[6],int) for r in initial[2]))
        if not all(checks.values()):raise ValueError('historical producer preconditions did not hold')
        def cmd(repo,*args):
            return json.loads(subprocess.check_output([cli,'--db',db,'--repo',repo,'--json',*args],cwd=tmp,env=env,stderr=subprocess.PIPE,timeout=70))
        def probe(repo,label):
            a=cmd(repo,'explore','focal')
            with session([cli,'--db',db,'--repo',repo,'serve','--mcp','--tools','explore,node,search'],env,tmp,tmp/'stderr.log') as (s,_,_):
                b=json.loads(s.tool('explore',{'query':'focal'}))
            ck(label+' actual CLI matches native MCP snapshot',a==b)
            ns={n['id']:n['name'] for n in a['nodes']}
            ck(label+' normal heuristic navigation preserved',any(ns[e['from']['id']]=='verify' and ns[e['to']['id']]=='focal' and e['kind']=='calls' and e['provenance']=='heuristic' for e in a['edges']))
            obs[label]={'revision':a['revision'],'qualified':a['blastRadius']['heuristicSitesQualified'],'groups':a['blastRadius']['groups']}
            return a['blastRadius']
        before=(sha(db),initial)
        g=probe('first','cold first');ck('missing publication certificate branch withholds unqualified heuristic caller sites',g['heuristicSitesQualified'] is False and not g['groups'])
        g=probe('second','cold second');ck('second historical repo also unqualified',g['heuristicSitesQualified'] is False and not g['groups'])
        ck('cold reads did not change archive bytes or schema/revisions',before==(sha(db),facts()))
        # Writer opens archive to publish only the first repository.
        f=roots['first']/'focal.ts';f.write_text(f.read_text()+'// republish actual source\n');cmd('first','sync',roots['first'])
        changed=facts()
        ck('only selected repo changed and qualifiers newly installed',set(changed[0])==qualified and changed[1]['first']!=initial[1]['first'] and changed[1]['second']==initial[1]['second'])
        g=probe('first','warm first');ck('current real republish permits call-site witness',g['heuristicSitesQualified'] is True and any(s['callerName']=='verify' for grp in g['groups'] for s in grp['directCallSites']))
        g=probe('second','warm untouched second');ck('writer + sibling publication cannot certify old rows',g['heuristicSitesQualified'] is False and not g['groups'])
        ck('both historical and current binaries unchanged',sha(old)==HISTORICAL and sha(cli)==subject)
        doc=dict(binary_sha256=subject,historical_writer_sha256=HISTORICAL,historical_writer_commit=REV,harness_sha256={str(p.relative_to(HERE.parent)):sha(p) for p in (Path(__file__),HERE.parent/'quality/public_mcp.py')},initial_source_sha256=initial_sources,final_source_sha256={f'{r}/{p.name}':sha(p) for r,folder in roots.items() for p in folder.iterdir()},old_actual_rows=initial[2],old_virtual_site_counts=virtual_rows,initial_qualifier_tables=initial[0],checks=checks,observed=obs,scope='Actual P12 writer-created archive, no DROP TABLE or schema edits. Current CLI and negotiated rmcp reads on the same local indexed archive.')
    out.write_text(json.dumps(doc,indent=2)+'\n');print(f'{sum(checks.values())}/{len(checks)}',[k for k,v in checks.items() if not v]);return all(checks.values())
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);[p.add_argument(k,type=Path) for k in ('binary','historical','out')];a=p.parse_args();raise SystemExit(0 if run(a.binary.resolve(),a.historical.resolve(),a.out.resolve()) else 1)
