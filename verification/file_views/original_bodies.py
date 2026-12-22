#!/usr/bin/env python3
"""Execute unedited source bodies. Native presentation mismatches remain real failures."""
import argparse,hashlib,importlib.util,json,os,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
PORTABLE=HERE.parent/'portable_bodies'/'run.py'
m=importlib.util.spec_from_file_location('portable_file_harness',PORTABLE);base=importlib.util.module_from_spec(m);m.loader.exec_module(base)
FILES=('node-file-view','symbol-lookup')
def inventory(up,inputs):
    result=json.loads(subprocess.check_output(['node',HERE/'sites.cjs',up],input=json.dumps({f'{n}.test.ts':s.decode() for n,s in inputs.items()}).encode()))
    rows={(r['file'],r['title']):r for r in result}
    if len(result)!=len(rows) or [sum(k[0]==f'{n}.test.ts' for k in rows) for n in FILES]!=[9,11]:raise ValueError('incomplete source test inventory')
    return rows
def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('upstream',type=Path);parser.add_argument('binary',type=Path);parser.add_argument('output',type=Path);a=parser.parse_args()
    up=a.upstream.resolve();inputs=base.pinned_tests(up,base.PIN,FILES);sites=inventory(up,inputs)
    os.environ['CODEWEAVE_FILE_BRIDGE']=str(HERE/'bridge.py')
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w);exe=tmp/'codeweave';shutil.copy2(a.binary.resolve(),exe)
        kw=dict(pattern='.',expected_count=20,alias_names=('../src/index','../src/mcp/tools'),adapter_path=HERE/'adapter.mjs',require_assertions=True)
        reference=base.lane(tmp,up,exe,False,inputs,**kw);native=base.lane(tmp,up,exe,True,inputs,**kw)
        if reference.keys()!=sites.keys() or native.keys()!=sites.keys() or base.pinned_tests(up,base.PIN,FILES)!=inputs:raise ValueError('change, skip, or incorrect test selection')
        for k,r in native.items():
            if r['status']=='failed' and ('Command failed' in r['failure'] or 'Traceback' in r['failure']):raise ValueError('broken native transport: '+str(k))
        result={'upstream':base.PIN,'binary_sha256':base.digest(exe),'source_sha256':{str(k.relative_to(HERE.parents[1])):base.digest(k)for k in [Path(__file__),HERE/'sites.cjs',HERE/'adapter.mjs',HERE/'bridge.py',HERE.parent/'query_explore'/'explore_public.py',PORTABLE]},'original_test_sha256':{n:hashlib.sha256(s).hexdigest()for n,s in inputs.items()},'scope':'Twenty unchanged original bodies. Native returns actual compact MCP text; path, coordinates and ambiguity are not rewritten as fake Markdown. findSymbolMatches/findAllSymbols project native node results; source retention enabled. See separate native data contract gates for semantic parity.','cases':[{**sites[k],'reference':reference[k],'rust':native[k]} for k in sorted(sites)]}
        a.output.write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n')
        count=lambda v:sum(s['status']=='passed' for s in v.values())
        print('Original:',count(reference),'/20. Native literal:',count(native),'/20')
        for k,r in native.items():
            if r['status']!='passed':print('Native literal difference',k[0],sites[k]['line'],r['failure'][:100])
        if count(reference)!=20:raise SystemExit('reference not green')
if __name__=='__main__':main()
