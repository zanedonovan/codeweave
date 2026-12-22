#!/usr/bin/env python3
"""Replay 46 unchanged, nonoverlapping pinned bodies; separate missing SDK operation vs assertion failures."""
import argparse,hashlib,importlib.util,json,re,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
S=importlib.util.spec_from_file_location('extraction_lane',H.parent/'extraction_bodies/run_extraction.py')
X=importlib.util.module_from_spec(S);S.loader.exec_module(X)
groups=['Import Extraction '+t for t in ['C/C++ return type capture (#645)','C++ macro-prefixed class/struct misparse (#946 → recovered in #1061)','C++ export-macro class recovery (#1061)','C++ in-body reflection-macro annotations do not collapse the class (UE)','C++ member/method-level export macros do not orphan declarations (UE)','C++ mid-line UE annotation macros do not collapse the enum/class (UE)','C++ dense Unreal-Engine header regression (#1160/#1158)','C++ universal macro-mangled name recovery','C++ templated base-class inheritance (#1043)','C leading attribute macro before typedef return type (#1211)','C++ stack-allocation construction (#1035)']]+['C/C++ kernel-port preParse blanks (R7a)']
def run(up,probe,baseline):
 pin=X.pinned_tests(up,X.PIN,('extraction',));select=H.parent/'extended_bodies/select.cjs'
 manifest=json.loads(subprocess.check_output(['node',select,up],input=json.dumps({'extraction.test.ts':{'source':pin['extraction'].decode(),'groups':groups}}).encode()))
 sizes=[sum(t['title'].startswith(g+' ') for t in manifest)for g in groups]
 assert sizes==[2,2,3,3,4,3,2,5,2,2,4,14] and len(manifest)==46
 ids={t['line'] for t in manifest};old=json.loads((H.parent/'quality/1703654/vitest-inventory.json').read_text())['files']['__tests__/extraction.test.ts']['cases']
 previous={t['line']:list(t.get('evidence',{})) for t in old if t['line'] in ids}
 assert len(previous)==46 and sum(not v for v in previous.values())==33 and all(set(v)<= {'raw_parse'} for v in previous.values())
 assert not ids.intersection(t['line'] for t in json.loads((H.parent/'swift_objc/extraction.json').read_text())['cases'])
 opts=dict(require_assertions=True,pattern='^(?:'+'|'.join(map(re.escape,groups))+') ',expected_count=46,adapter_path=H/'adapter.mjs',support_modules={'source-core.mjs':X.HERE/'adapter.mjs'},alias_names=X.ALIASES)
 with tempfile.TemporaryDirectory() as w:
    base=Path(w);original=X.lane(base,up,probe,False,pin,**opts);native=X.lane(base,up,probe,True,pin,**opts)
 assert set(original)==set(native)=={(r['file'],r['title']) for r in manifest} and pin==X.pinned_tests(up,X.PIN,('extraction',))
 rows=[]
 for t in manifest:
    k=(t['file'],t['title']);a,b=original[k],native[k];failure=b.get('failure','')
    assert a['status']=='passed' and (b['status']=='passed' or failure.startswith(('AssertionError:','Error: NativeExtractionError:','NativeExtractionError:')) or baseline and failure.startswith('Error: Missing isolated normalizer')),(k,b)
    rows.append(dict(**t,reference=a,rust=b,previous=previous[t['line']],phase='missing SDK' if 'Missing isolated' in failure else 'parse refused' if 'NativeExtractionError' in failure else 'body_asserted' if b['status']=='passed' else 'body_assertion_failed'))
 return dict(scope='46 source-library/normalizer bodies, not whole-project compile or automatic call resolution',baseline=baseline,upstream=X.PIN,reference_pass=46,rust_pass=sum(r['rust']['status']=='passed' for r in rows),phases={k:sum(r['phase']==k for r in rows) for k in sorted({r['phase'] for r in rows})},probe_sha256=X.digest(probe),source_sha256=hashlib.sha256(pin['extraction']).hexdigest(),harness_sha256={str(x.relative_to(H.parent.parent)):X.digest(x)for x in [Path(__file__).resolve(),select,Path(X.__file__),H/'adapter.mjs',X.HERE/'adapter.mjs',H.parent/'portable_bodies/run.py',H.parent.parent/'crates/extract/examples'/('portable_body_probe.rs' if baseline else 'c_family_probe.rs')]},cases=rows)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('probe',type=Path);p.add_argument('output',type=Path);p.add_argument('--baseline',action='store_true');a=p.parse_args();d=run(a.upstream.resolve(),a.probe.resolve(),a.baseline);a.output.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n');print(d['rust_pass'],d['phases'])
