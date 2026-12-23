"""Twenty original bodies; only operations with an actual native implementation are attempted."""
import argparse,hashlib,importlib.util,json,os,re,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
S=importlib.util.spec_from_file_location('portable',H.parent/'portable_bodies/run.py');P=importlib.util.module_from_spec(S);S.loader.exec_module(P)
G={'scip-guard':['scip-guard unit rules','scip-guard real lifecycle'],'symbol-parser':['SCIP symbol-header parser (registry phase 0)'],'scip-phonebook':['scip phonebook (SharedArrayBuffer codec)']}
LINES={'scip-guard':[104,146,156,244,322,381,474,526,627,665,695],'symbol-parser':[13,28,36,41,48,55],'scip-phonebook':[23,48,56]}
NO={104:'remote coverage probe/fail-open',146:'JS remote exception tag',156:'private writable store/table API',322:'private run flag + remote push',474:'private run flag, lock and remote push',526:'private run flag + remote push',627:'in-process JS applying-scip progress callback',695:'private run flag + remote push'}
def measure(up,cli,sdk,legacy):
    pinned=P.pinned_tests(up,P.PIN,list(G));selector=H.parent/'extended_bodies/select.cjs'
    rows=json.loads(subprocess.check_output(['node',selector,up],input=json.dumps({f'{f}.test.ts':dict(source=src.decode(),groups=G[f])for f,src in pinned.items()}).encode()))
    assert all([r['line']for r in rows if r['file']==f+'.test.ts']==l for f,l in LINES.items())
    assert len(rows)==20 and sum(r['expect_sites']for r in rows)==110
    for r in rows:
        f=r['file'];line=r['line'];reason= ('JS SharedArrayBuffer worker codec' if f=='scip-phonebook.test.ts' else NO.get(line) if f=='scip-guard.test.ts' else None)
        if legacy and(f=='symbol-parser.test.ts'or line==244):reason='no .66 diagnostic API'
        r['native_exclusion']=reason
    original=list(rows);supported=[r for r in rows if not r['native_exclusion']]
    env0=dict(os.environ);os.environ['SCIP24_SDK']=str(sdk)
    try:
        # Keep any historical ELF counters separate from a coverage-instrumented candidate.
        if legacy:os.environ['LLVM_PROFILE_FILE']=os.devnull
        with tempfile.TemporaryDirectory()as d:
            lanes=[]
            for port,rs in [(False,original),(True,supported)]:
                subset={f:pinned[f]for f in G if any(r['file']==f+'.test.ts'for r in rs)}
                aliases=('../src/directory','../src/utils','../src/db/scip-guard','../src/extraction/scip-adapter','../src/registry/symbol-parser','../src/extraction/grammars','../src')
                pattern='^(?:'+'|'.join(re.escape(r['title']) for r in rs)+')$'
                try:
                    lanes.append(P.lane(Path(d),up,cli,port,subset,pattern=pattern,expected_count=len(rs),adapter_path=H/'adapter.mjs',alias_names=aliases,require_assertions=True))
                except ValueError:
                    q=Path(d)/('native'if port else'reference')/'result.json'
                    if q.exists():
                        errors=[(x['name'],x.get('message'))for x in json.loads(q.read_text())['testResults']if x.get('message')]
                        print('suite errors:',errors,flush=True)
                    raise
    finally:os.environ.clear();os.environ.update(env0)
    for r in rows:
        k=(r['file'],r['title']);r['reference']=lanes[0][k];assert r['reference']['status']=='passed'
        r['rust']=lanes[1].get(k,{'status':'reference-only','reason':r['native_exclusion']})
        if r['rust']['status']=='failed':
            e=r['rust']['failure'];assert 'NATIVE_REFUSED:'in e or 'AssertionError:'in e,(r,e)
            r['rust']['phase']='native-publication-refusal-before-first-assert' if r['line']in(381,665) else 'original-assertion'
    return dict(upstream=P.PIN,cli_sha256=P.digest(cli),sdk_sha256=P.digest(sdk),sources={k:hashlib.sha256(v).hexdigest()for k,v in pinned.items()},harness_sha256={str(x.relative_to(H.parents[1])):P.digest(x)for x in [Path(__file__),H/'adapter.mjs',selector,H.parent/'portable_bodies/run.py']},cases=rows)
if __name__=='__main__':
    a=argparse.ArgumentParser();a.add_argument('up',type=Path);a.add_argument('cli',type=Path);a.add_argument('sdk',type=Path);a.add_argument('out',type=Path);a.add_argument('--legacy',action='store_true');v=a.parse_args();m=measure(v.up.resolve(),v.cli.resolve(),v.sdk.resolve(),v.legacy);v.out.write_text(json.dumps(m,indent=2)+'\n');print({k:sum(r['rust']['status']==k for r in m['cases'])for k in ['passed','failed','reference-only']},[(r['line'],r['rust']['failure']) for r in m['cases'] if r['rust']['status']=='failed'])
