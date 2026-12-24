"""Replay 19 previously paired unchanged original bodies with independently selected real native output modes."""
import argparse, hashlib, importlib.util, json, os, re, shutil, subprocess, tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
LOAD=HERE.parent/'portable_bodies/run.py'
spec=importlib.util.spec_from_file_location('portable',LOAD);B=importlib.util.module_from_spec(spec);spec.loader.exec_module(B)
AST=HERE.parent/'cli_entrypoints/literals.cjs'
ASSERT=HERE.parent/'task_context/assertions.mjs'
STDIO=HERE/'native_stdio.mjs'
FILE_AST=HERE.parent/'file_views/sites.cjs'
FILES={'node-file-view':[66,76,82,90,95,102,108,116,122],'symbol-lookup':[218],
       'explore-output-budget':[195,204,212,222,230,243,252],
       'explore-result-count':[84], 'explore-synth-constant-endpoints':[50]}

def run(up,cli,out):
    inputs=B.pinned_tests(up,B.PIN,FILES);binsha=B.digest(cli);sites=[]
    for f,src in inputs.items():
        if f in ('node-file-view','symbol-lookup'):
            rows=json.loads(subprocess.check_output(['node',FILE_AST,up],input=json.dumps({f+'.test.ts':src.decode()}).encode()))
        else:
            rows=json.loads(subprocess.check_output(['node',AST,up],input=json.dumps(dict(file=f+'.test.ts',source=src.decode())).encode()))
        sites += [r for r in rows if r['line'] in FILES[f]]
    if len(sites)!=19 or len({(r['file'],r['title'],r['line']) for r in sites})!=19 or sum(r['expect_sites'] for r in sites)!=47:raise ValueError('pinned declaration drift')
    with tempfile.TemporaryDirectory() as w:
        lanes={}
        for lane in ('reference','default_no_retain','default_retained','markdown_no_retain','markdown_retained'):
            root=Path(w)/lane;tests=root/'__tests__';tests.mkdir(parents=True)
            for path in ('src','node_modules'):(root/path).symlink_to(up/path)
            for f,src in inputs.items():(tests/(f+'.test.ts')).write_bytes(src)
            shutil.copyfile(ASSERT,root/'assertions.mjs'); aliases=[]
            if lane!='reference':
                shutil.copyfile(HERE/'adapter.mjs',root/'adapter.mjs');shutil.copyfile(STDIO,root/'native_stdio.mjs')
                aliases=[{'find':f,'replacement':str(root/'adapter.mjs')} for f in ('../src/mcp/tools','../src/index')]
            (root/'vitest.config.mjs').write_text('export default '+json.dumps({'resolve':{'alias':aliases},'test':{'setupFiles':['./assertions.mjs'],'include':['__tests__/*.test.ts'],'maxWorkers':1,'minWorkers':1,'fileParallelism':False,'testTimeout':45000,'hookTimeout':90000,'cache':False}}))
            tmp=root/'tmp';tmp.mkdir();home=root/'home';home.mkdir()
            env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_','GOOGLE_','CLOUDSDK_','CURATED_','INDEXED_'))}
            counter=root/'count.jsonl';result=root/'result.json'
            env.update(HOME=str(home),XDG_CACHE_HOME=str(home/'cache'),XDG_CONFIG_HOME=str(home/'config'),TMPDIR=str(tmp),CONTEXT_ASSERTIONS=str(counter),CODEWEAVE_BODY_BINARY=str(cli),CURATED_RETAIN='yes' if lane.endswith('_retained') else 'no',INDEXED_RENDER='markdown' if lane.startswith('markdown_') else 'json',SPANNERCG_KERNEL='0',SPANNERCG_NO_DAEMON='1',SPANNERCG_NO_WATCH='1',SPANNERCG_WORKERS='1',SPANNERCG_TELEMETRY='0')
            env.setdefault('LLVM_PROFILE_FILE',str(tmp/'coverage-%m-%p.profraw'))
            wanted=[s['title'] for s in sites]
            filt='^(?:'+'|'.join(map(re.escape,wanted))+')$'
            v=subprocess.run(['node',up/'node_modules/vitest/vitest.mjs','run','--root',root,'--config',root/'vitest.config.mjs','--reporter=json','--outputFile',result,'--testNamePattern',filt],cwd=root,env=env,capture_output=True,timeout=240)
            if not result.exists():raise ValueError(v.stderr.decode()[-1500:])
            doc=json.loads(result.read_text())
            for block in doc["testResults"]:
                if block.get("message"):raise ValueError(lane+": "+block["message"][:1800])
            cases=B.checked_cases(doc,v.returncode,(v.stdout+v.stderr).decode(errors='replace'),root,len(wanted),list(FILES))
            rec=[json.loads(s) for s in counter.read_text().splitlines()];counts={r['title']:r['calls'] for r in rec}
            if len(rec)!=len(counts) or set(counts)!=set(wanted):raise ValueError('assertion ledger mismatch')
            for (_,t),c in cases.items():
                if 'BROKEN_PORTABLE_ADAPTER_TRANSPORT' in c.get('failure','') or 'UNSUPPORTED_PORTABLE_ADAPTER_OPERATION' in c.get('failure',''):
                    raise ValueError(f'{lane}: broken adapter for {t}')
                c.update(observed_assertion_calls=counts[t],asserted=counts[t]>0)
                if c['status']=='passed' and not c['asserted']:raise ValueError('unasserted success')
            lanes[lane]=cases
    rows=[{**s,**{k:c.get((s['file'],s['title'])) for k,c in lanes.items()},'unpaired_reason':None} for s in sites]
    if inputs!=B.pinned_tests(up,B.PIN,FILES) or binsha!=B.digest(cli):raise ValueError('subject changed')
    totals={k:dict(executed=len(c),passed=sum(v['status']=='passed' for v in c.values()),assertion_calls=sum(v['observed_assertion_calls'] for v in c.values())) for k,c in lanes.items()}
    out.write_text(json.dumps(dict(upstream=B.PIN,binary_sha256=binsha,suite_sha256={f:hashlib.sha256(v).hexdigest() for f,v in inputs.items()},harness_sha256={str(p.relative_to(HERE.parent)):B.digest(p) for p in (Path(__file__).resolve(),HERE/'adapter.mjs',AST,FILE_AST,ASSERT,LOAD,STDIO)},scope='Four actual native official stdio lanes, no output rewriting. Default JSON and explicit Markdown separately reported, retention opt-in; zero new denominator. #195 uses original renderer ceiling as independent oracle. Fenced file output is intentionally not the original no-fence contract.',counts=totals,cases=rows),indent=2,ensure_ascii=False)+'\n')
    print(totals)
    return totals['reference']['passed']==19
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);[p.add_argument(k,type=Path) for k in ('upstream','binary','out')];a=p.parse_args();raise SystemExit(0 if run(a.upstream.resolve(),a.binary.resolve(),a.out.resolve()) else 1)
