#!/usr/bin/env python3
"""Four unchanged reverse-file-dependency bodies, not evidence for any specific associated call."""
import argparse,hashlib,json,os,re,shutil,subprocess,sys,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
PORT=HERE.parent/'portable_bodies'; EXT=HERE.parent/'extended_bodies';SELECT=EXT/'select.cjs'
sys.path.insert(0,str(PORT));from run import PIN,lane,pinned_tests,digest
GROUP='Rust cross-module recall'
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for key in ['upstream','binary','probe','out']:p.add_argument('--'+key,type=Path,required=True)
    p.add_argument('--strict',action='store_true');a=p.parse_args()
    up=a.upstream.resolve();exe=a.binary.resolve();probe=a.probe.resolve();pinned=pinned_tests(up,PIN,['extraction'])
    selected=json.loads(subprocess.check_output(['node',SELECT,up],input=json.dumps({'extraction.test.ts':{'source':pinned['extraction'].decode(),'groups':[GROUP]}}).encode()))
    lookup={(r['file'],r['title']):r for r in selected}
    if [r['line'] for r in selected]!=[8977,8992,9009,9025] or sum(r['expect_sites']for r in selected)!=5:raise ValueError('wrong suite')
    support={'graph.mjs':HERE.parent/'graph_bodies'/'adapter.mjs','old-graph.mjs':EXT/'graph-adapter.mjs','cli-core.mjs':PORT/'adapter.mjs'}
    opts=dict(pattern='^'+re.escape(GROUP)+' ',expected_count=4,adapter_path=HERE/'adapter.mjs',support_modules=support,
              alias_names=('../src/extraction/languages/c-cpp','../src/extraction/grammars','../src/extraction','../src/utils','../src'),require_assertions=True)
    with tempfile.TemporaryDirectory() as w:
        cli=Path(w)/'codeweave';sdk=Path(w)/'probe'
        shutil.copy2(exe,cli);shutil.copy2(probe,sdk);exe=cli
        os.environ['CODEWEAVE_GRAPH_PROBE']=str(sdk);cli_sha=digest(cli);sdk_sha=digest(sdk)
        ref=lane(Path(w),up,exe,False,pinned,**opts);rust=lane(Path(w),up,exe,True,pinned,**opts)
        if pinned_tests(up,PIN,['extraction'])!=pinned or ref.keys()!=lookup.keys() or rust.keys()!=lookup.keys():raise ValueError('site mismatch')
    rows=[{**r,'reference':ref[(r['file'],r['title'])],'rust':rust[(r['file'],r['title'])]} for r in selected]
    data=dict(upstream=PIN,binary_sha256=cli_sha,sdk_probe_sha256=sdk_sha,source_sha256=hashlib.sha256(pinned['extraction']).hexdigest(),
              transport_sha256={str(x.relative_to(HERE.parents[1])):digest(x) for x in [HERE/'adapter.mjs',HERE/'reverse_bodies.py',PORT/'run.py',SELECT,*support.values()]},
              scope='One entire original Rust cross-module recall suite, exact source and assertions. Checks directed reverse dependencies, not why a particular dependency exists or a Rust function was called. Native uses CLI index and SDK LocalGraph.',cases=rows)
    a.out.write_text(json.dumps(data,indent=2)+'\n')
    print([(r['line'],r['reference'],r['rust'])for r in rows])
    if not all(r['reference']['status']=='passed' for r in rows) or a.strict and not all(r['rust']['status']=='passed'for r in rows):raise SystemExit(1)
if __name__=='__main__':main()
