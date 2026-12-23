"""22 pinned portal backend declarations against original; 15 actually paired. No browser claim."""
import argparse,hashlib,importlib.util,json,os,subprocess,tempfile
from pathlib import Path
from unittest.mock import patch
HERE=Path(__file__).resolve().parent
spec=importlib.util.spec_from_file_location('bodies',HERE.parent/'portable_bodies/run.py')
B=importlib.util.module_from_spec(spec);spec.loader.exec_module(B)
SORTED=[42,47,54,64,71,78,103,120,146,158,171,177,187,222,250,283,306,313,327,334,355,365]
EXCLUDED={222,250,283,306,313,327,334}
def h(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def run(up,binary,probe,out):
    tests=B.pinned_tests(up,B.PIN,['portal-code-search']); key='portal-code-search.test.ts'; before=[h(binary),h(probe)]
    scanner=HERE.parent/'file_views/sites.cjs'; rows=json.loads(subprocess.check_output(['node',scanner,up],input=json.dumps({key:tests['portal-code-search'].decode()}).encode()))
    assert [r['line'] for r in rows]==SORTED
    with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ,{'CODEWEAVE_PORTAL_PROBE':str(probe)}):
        tmp=Path(tmp);ref=B.lane(tmp,up,binary,False,tests,pattern='.',expected_count=22,require_assertions=True)
        cand=B.lane(tmp,up,binary,True,tests,pattern='^(findMatchLines|buildSnippetBlocks|suggestSymbols|searchSymbol|getFileForViewer) ',expected_count=15,require_assertions=True,alias_names=['../src/portal/code-search'],adapter_path=HERE/'adapter.mjs')
    cases=[];assert len(ref)==22 and len(cand)==15 and all(v['status']=='passed' for v in ref.values()) and before==[h(binary),h(probe)]
    for row in rows:
        k=(key,row['title']);assert (k in cand)==(row['line'] not in EXCLUDED)
        cases.append(dict(file=key,line=row['line'],title=k[1],expect_sites=row['expect_sites'],reference=ref[k],rust=cand.get(k),not_attempted='deferred graph expansion or popularity backend' if k not in cand else None))
    out.write_text(json.dumps(dict(upstream=B.PIN,binary_sha256=before[0],probe_sha256=before[1],suite_sha256=h(up/'__tests__'/key),harness_sha256={str(p.relative_to(HERE.parent)):h(p) for p in (Path(__file__).resolve(),HERE/'adapter.mjs',HERE.parent/'portable_bodies/run.py',scanner)},scope='First six helper and nine injected store tests exercise real Rust algorithms with original fixture rows, not SQLite or any GUI. Separate live CLI/HTTP receipt.',cases=cases),indent=2)+'\n')
    print(f"Reference 22/22. Port {sum(v['status']=='passed' for v in cand.values())}/15, 7 reference only.")
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);[p.add_argument(k,type=Path) for k in ('upstream','binary','probe','out')];a=p.parse_args();run(*(x.resolve() for x in (a.upstream,a.binary,a.probe,a.out)))
