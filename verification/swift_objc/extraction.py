#!/usr/bin/env python3
"""Replay ten unchanged whole upstream bodies via the existing raw library probe."""
import argparse,hashlib,importlib.util,json,re,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
S=importlib.util.spec_from_file_location('extra_lane',H.parent/'extraction_bodies/run_extraction.py')
X=importlib.util.module_from_spec(S);S.loader.exec_module(X)
groups=['Import Extraction Swift imports','Import Extraction C++ macro-prefixed function names (#1093 follow-up)']
def run(up,probe):
 pin=X.pinned_tests(up,X.PIN,('extraction',))
 select=H.parent/'extended_bodies/select.cjs'
 manifest=json.loads(subprocess.check_output(['node',select,up],input=json.dumps({'extraction.test.ts':{'source':pin['extraction'].decode(),'groups':groups}}).encode()))
 assert [sum(t['title'].startswith(g+' ') for t in manifest)for g in groups]==[4,6]
 opts=dict(require_assertions=True,pattern='^(?:'+'|'.join(map(re.escape,groups))+') ',expected_count=10,adapter_path=H/'extra-adapter.mjs',support_modules={'source-core.mjs':X.HERE/'adapter.mjs'},alias_names=X.ALIASES)
 with tempfile.TemporaryDirectory() as w:
    base=Path(w);original=X.lane(base,up,probe,False,pin,**opts);native=X.lane(base,up,probe,True,pin,**opts)
 assert set(original)==set(native)=={(r['file'],r['title']) for r in manifest}
 assert pin==X.pinned_tests(up,X.PIN,('extraction',))
 rows=[]
 for t in manifest:
    k=(t['file'],t['title']); a,b=original[k],native[k]; assert a['status']=='passed' and (b['status']=='passed' or b.get('failure','').startswith(('AssertionError:','Error: NativeExtractionError:','NativeExtractionError:'))),(k,b)
    rows.append(dict(**t,original=a,rust=b))
 return dict(level='unchanged full-body native library replay, not graph or compiler proof',upstream=X.PIN,sources_sha256={'extraction.test.ts':hashlib.sha256(pin['extraction']).hexdigest()},runner_sha256={str(x.relative_to(H.parent.parent)):X.digest(x) for x in [Path(__file__).resolve(),select,Path(X.__file__),X.HERE/'adapter.mjs',H/'extra-adapter.mjs',H.parent/'portable_bodies/run.py',H.parent.parent/'crates/extract/examples/swift_objc_probe.rs']},probe_sha256=X.digest(probe),groups={g:{'rust_pass':sum(r['rust']['status']=='passed' for r in rows if r['title'].startswith(g+' ')),'total':sum(r['title'].startswith(g+' ') for r in rows)}for g in groups},cases=rows)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('probe',type=Path);p.add_argument('output',type=Path);a=p.parse_args();d=run(a.upstream.resolve(),a.probe.resolve());a.output.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n');print(d['groups'])
