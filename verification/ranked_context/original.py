"""Both complete pinned suites, with actual bounded native context instead of invented Markdown."""
import argparse,hashlib,importlib.util,json,os,subprocess,tempfile
from pathlib import Path
from unittest.mock import patch
HERE=Path(__file__).resolve().parent
spec=importlib.util.spec_from_file_location('lane',HERE.parent/'portable_bodies/run.py')
lib=importlib.util.module_from_spec(spec);spec.loader.exec_module(lib)
GROUPS={'context-ranking':[30,36,41,56,62,67,79,92,102,107,159,178,190],'adaptive-explore-sizing':[272,291,312,323,333,354,372,390]}
def h(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def run(up,cli,probe,out):
    inputs=lib.pinned_tests(up,lib.PIN,GROUPS);before=(h(cli),h(probe));rows=[]
    scanner=HERE.parent/'quality/test_declarations.cjs'
    sites=json.loads(subprocess.check_output(['node',scanner,up,'--all-static-titles']))
    with tempfile.TemporaryDirectory() as work, patch.dict(os.environ,{'CODEWEAVE_RANK_PROBE':str(probe),'CODEWEAVE_CAPTURE':str(out)}):
        for suite,lines in GROUPS.items():
            pinned={suite:inputs[suite]};base=Path(work)/suite;f=suite+'.test.ts'
            fixture=lib.lane(base,up,cli,False,pinned,pattern='.',expected_count=len(lines),require_assertions=True)
            rust=lib.lane(base,up,cli,True,pinned,pattern='.',expected_count=len(lines),require_assertions=True,
                alias_names=['../src/index','../src/search/query-utils','../src/mcp/tools'],adapter_path=HERE/'adapter.mjs',support_modules={'native_stdio.mjs':HERE.parent/'config_navigation/adapter.mjs'})
            observed=sites['__tests__/'+f]
            assert [v['line'] for v in observed]==lines and set(rust)==set(fixture)=={(f,v['full_title']) for v in observed}
            for v in observed:
                title=v['full_title'];k=(f,title)
                rows.append(dict(file=f,line=v['line'],title=title,reference=fixture[k],rust=rust[k]))
    assert len(rows)==21 and all(r['reference']['status']=='passed' for r in rows) and before==(h(cli),h(probe))
    data=dict(upstream=lib.PIN,binary_sha256=before[0],probe_sha256=before[1],harness_sha256={str(p.relative_to(HERE.parent)):h(p) for p in (Path(__file__).resolve(),HERE/'adapter.mjs',scanner,HERE.parent/'config_navigation/adapter.mjs',HERE.parent/'portable_bodies/run.py')},
        suite_sha256={n:hashlib.sha256(b).hexdigest() for n,b in inputs.items()},fixture_sha256={str(p.relative_to(out)):h(p) for p in sorted(out.rglob('*')) if p.is_file()},
        scope='Original fixture/expectations. Probe is production Rust lexical functions, native catalog uses indexed evidence; SDK reply is unmodified compact JSON rather than TS Markdown. L79 uses only indexed retained manifests, no local fallback. L190 negative Markdown assertion alone cannot establish renderer equivalence.',cases=rows)
    (out/'original.json').write_text(json.dumps(data,indent=2)+'\n')
    print([(s,sum(r['rust']['status']=='passed' for r in rows if r['file']==s+'.test.ts'),len(v)) for s,v in GROUPS.items()])
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('binary',type=Path);p.add_argument('probe',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    a.out.mkdir(parents=True,exist_ok=False);run(a.upstream.resolve(),a.binary.resolve(),a.probe.resolve(),a.out.resolve())
