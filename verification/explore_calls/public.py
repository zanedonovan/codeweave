"""Measure locations and chains through both public readers; never synthesize Markdown."""
import argparse,hashlib,json,os,sqlite3,subprocess,sys,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent/'quality'))
from public_mcp import session
def digest(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def run(cli,inputs):
    hashes=json.loads((inputs/'original.json').read_text())['fixture_sha256']
    roots=inputs/'inputs'
    if hashes!={str(p.relative_to(roots)):digest(p) for p in roots.rglob('*.ts')}:raise ValueError('input changed')
    start=digest(cli);checks=[];observations={};ranking=[]
    def ck(key,expr):
        if not expr:raise AssertionError(key)
        checks.append(key)
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w);db=tmp/'index.sqlite';env={**os.environ,'HOME':w,'LLVM_PROFILE_FILE':str(tmp/'prof-%p.profraw')};log=tmp/'stderr.log'
        def cmd(repo,*args):
            r=subprocess.run([cli,'--db',db,'--repo',repo,*args],capture_output=True,env=env,timeout=40,check=True)
            return json.loads(r.stdout)
        for repo,which,retain in [('blast','blast',True),('no-source','blast',False),('ranking','ranking',True)]:
            cmd(repo,'index',str(roots/which),*(['--store-source'] if retain else []))
        def serve(repo):return session([cli,'--db',db,'--repo',repo,'serve','--mcp','--tools','all'],env,tmp,log)
        def both(client,repo,query):
            a=cmd(repo,'explore',query);text=client.tool('explore',{'query':query});b=json.loads(text)
            ck(f'{repo}:{query} CLI=MCP and decoded text within byte budget',a==b and len(text.encode())<=a['outputByteBudget'])
            return a
        def exact(a,name):
            groups=[g for g in a['blastRadius']['groups'] if g['name']==name]
            if len(groups)>1:raise ValueError('ambiguous observed witness')
            return groups[0] if groups else None
        def site_check(c,repo,site):
            q="""select src.path,dst.name from edge e join node src on e.repo=src.repo and e.src=src.id
              join node dst on e.repo=dst.repo and e.dst=dst.id
              where e.repo=? and e.src=? and e.dst=? and e.kind='calls' and e.line=? and e.col=? and e.provenance=?"""
            hits=c.execute(q,(repo,site['callerId'],site['calleeId'],site['line'],site['column'],site['provenance'])).fetchall()
            if len(hits)!=1 or hits[0][0]!=site['callerFile']:return False
            line=(roots/'blast'/site['callerFile']).read_text().splitlines()[site['line']-1]
            return hits[0][1] in line and site['column']<len(line)
        with sqlite3.connect(f'{db.as_uri()}?mode=ro',uri=True) as db_ro:
            for repo in ('blast','no-source'):
                with serve(repo) as (c,_,version):
                    for q,want in [('target','src/feature.test.ts'),('deepHelper','src/mid.test.ts'),('untestedHelper',None),('lonelyLeaf',None)]:
                        out=both(c,repo,q);g=exact(out,q);blast=out['blastRadius']
                        ck(repo+':'+q+' bounded 3-hop snapshot',blast['maxCallerHops']==3 and not blast['truncated'] and out['repo']==repo)
                        if q=='lonelyLeaf':
                            ck(repo+': isolated has no incident call entry',g is None);continue
                        if not g:raise ValueError('missing exact root '+q)
                        ck(repo+':'+q+' complete actual incoming sites',g['directCallSites'] and not g['incomplete'] and all(s['calleeId']==g['rootId'] and site_check(db_ro,repo,s) for s in g['directCallSites']))
                        ck(repo+':'+q+' no excerpt in location evidence',all(set(s)=={'callerId','calleeId','callerFile','callerName','line','column','provenance'} for s in g['directCallSites']))
                        tests=g['testFileEvidence'];ck(repo+':'+q+' exact test-like paths',[t['file'] for t in tests]==([want] if want else []))
                        for t in tests:
                            ss=t['calls'];ck(repo+':'+q+' continuous directed calls from nested test',t['hops']==len(ss)==(2 if q=='deepHelper' else 1) and t['file']==ss[0]['callerFile'] and ss[-1]['calleeId']==g['rootId'] and all(s['calleeId']==n['callerId'] for s,n in zip(ss,ss[1:])) and all(site_check(db_ro,repo,s) for s in ss))
                        if repo=='blast':observations[q]=g
                        else:
                            ck('sans-source:'+q+' same call-site proof',g==observations[q] and all(not n.get('code',{}).get('available') for n in out['nodes']))
                    # Native's schema declines bad shapes/coercions intentionally.
                    for name,args in [('search',{'query':None}),('search',{'query':'target','limit':'abc'}),('search',{'query':'target','limit':999999}),('impact',{'symbol':[]})]:
                        try:c.tool(name,args)
                        except ValueError:ck(repo+': '+name+' declined '+str(args),True)
                        else:raise ValueError('invalid native args accepted')
                    try:c.tool('node',{'symbol':'target','projectPath':str(tmp)})
                    except ValueError:ck(repo+': SDK does not open arbitrary checkout',True)
                    else:raise ValueError('unbound root path was accepted')
        with serve('ranking') as (client,_,_):
            for q in ('item service','DataService read load'):
                out=both(client,'ranking',q)
                sourced=[]
                for n in out['nodes']:
                    if n.get('code',{}).get('available') and n['filePath'] not in sourced:sourced.append(n['filePath'])
                ranking.append({'query':q,'sourced_files':sourced,'pass':'api/item/service.ts' in sourced and (q=='item service' or sourced[0]=='api/item/service.ts')})
    if digest(cli)!=start:raise ValueError('subject changed')
    return dict(binary_sha256=start,harness_sha256={str(p.relative_to(HERE.parent)):digest(p) for p in (Path(__file__).resolve(),HERE.parent/'quality/public_mcp.py')},fixture_sha256=hashes,checks=checks,observed=observations,ranking=ranking)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('inputs',type=Path);p.add_argument('out',type=Path)
    a=p.parse_args();d=run(a.binary.resolve(),a.inputs.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n');print(len(d['checks']),'passed; ranking',[(r['query'],r['pass']) for r in d['ranking']])
