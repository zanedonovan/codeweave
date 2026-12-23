"""Replay five complete pinned CLI/MCP process suites. The native child receives the original argv and frames."""
import argparse, hashlib, importlib.util, json, os, shutil, subprocess, tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
LOAD=HERE.parent/'portable_bodies/run.py'
spec=importlib.util.spec_from_file_location('portable',LOAD);B=importlib.util.module_from_spec(spec);spec.loader.exec_module(B)
ASSERT=HERE.parent/'task_context/assertions.mjs'
EXPAND=HERE.parent/'quality/phase23_parameters.cjs'
FILES={'cli-repo-flag':[81,96],'cli-version':[44,49,53,59,66],'cli-no-color':[86,93,98,103,111,117],
       'mcp-initialize':[126,138,166],'mcp-roots':[104,136,161]}
DYNAMIC={'cli-repo-flag':[81,96],'cli-version':[44]}
def srcsites(up,sources):
    rows=[]
    def invoke(tool,payload):return json.loads(subprocess.check_output(['node',tool,up],input=json.dumps(payload).encode()))
    for f,source in sources.items():
        data=dict(file=f+'.test.ts',source=source.decode());rs=invoke(HERE/'literals.cjs',data)
        if f in DYNAMIC:rs.extend(invoke(EXPAND,{**data,'lines':DYNAMIC[f]}))
        if {r['line'] for r in rs}!=set(FILES[f]):raise ValueError('incomplete source identity '+f)
        rows+=rs
    unique={(r['file'],r['line']):r['expect_sites'] for r in rows}
    if len(rows)!=35 or len(unique)!=19 or sum(unique.values())!=41 or len({r['title'] for r in rows})!=35:raise ValueError('inventory drift')
    return rows

def lane(base,up,cli,sources,kind,package):
    root=base/kind;tests=root/'__tests__';tests.mkdir(parents=True)
    (root/'node_modules').symlink_to(up/'node_modules');(root/'src').symlink_to(up/'src')
    for f,s in sources.items():(tests/(f+'.test.ts')).write_bytes(s)
    (root/'package.json').write_bytes(package)  # actual original expected version, also for the native comparison
    shutil.copyfile(ASSERT,root/'assertions.mjs');aliases=[]
    if kind=='reference':(root/'dist').symlink_to(up/'dist')
    else:
        shutil.copyfile(HERE/'graph.mjs',root/'graph.mjs')
        child=root/'dist/bin/codegraph.js';child.parent.mkdir(parents=True)
        # Upstream package.json is ESM; stdin is inherited by the replacement.
        child.write_text((HERE/'launcher.cjs').read_text())
        aliases=[{'find':'../src','replacement':str(root/'graph.mjs')}]
    (root/'vitest.config.mjs').write_text('export default '+json.dumps({'resolve':{'alias':aliases},'test':{'setupFiles':['./assertions.mjs'],'include':['__tests__/**/*.test.ts'],'maxWorkers':1,'minWorkers':1,'fileParallelism':False,'testTimeout':45000,'hookTimeout':90000,'cache':False}}))
    home=root/'home';home.mkdir();tmp=root/'tmp';tmp.mkdir();counts=root/'count.jsonl';result=root/'result.json'
    env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_','GOOGLE_','CLOUDSDK_'))}
    env.update(HOME=str(home),TMPDIR=str(tmp),XDG_CACHE_HOME=str(home/'cache'),XDG_CONFIG_HOME=str(home/'config'),CONTEXT_ASSERTIONS=str(counts),CODEWEAVE_BODY_BINARY=str(cli),SPANNERCG_KERNEL='0',SPANNERCG_NO_DAEMON='1',SPANNERCG_TELEMETRY='0',SPANNERCG_WORKERS='1',SPANNERCG_MCP_TOOLS='explore,status')
    env.setdefault('LLVM_PROFILE_FILE',str(tmp/'coverage-%m-%p.profraw'))
    r=subprocess.run(['node',up/'node_modules/vitest/vitest.mjs','run','--root',root,'--config',root/'vitest.config.mjs','--reporter=json','--outputFile',result],cwd=root,env=env,capture_output=True,timeout=240)
    if not result.exists():raise ValueError(r.stderr.decode()[-1500:])
    cases=B.checked_cases(json.loads(result.read_text()),r.returncode,(r.stdout+r.stderr).decode(errors='replace'),base,35,list(FILES))
    records=[json.loads(s) for s in counts.read_text().splitlines()];c={a['title']:a['calls'] for a in records}
    if len(c)!=len(records) or set(c)!={t for _,t in cases}:raise ValueError('incomplete assertion observations')
    for (_,t),v in cases.items():
        v.update(observed_assertion_calls=c[t],asserted=c[t]>0)
        if v['status']=='passed' and not v['asserted']:raise ValueError('unasserted success')
    return cases
def run(up,cli,out):
    inputs=B.pinned_tests(up,B.PIN,FILES);binsha=B.digest(cli)
    pkg=subprocess.check_output(['git','-C',up,'show',B.PIN+':package.json'])
    with tempfile.TemporaryDirectory() as w:
        lanes={k:lane(Path(w),up,cli,inputs,k,pkg) for k in ('reference','rust')}
    sites=srcsites(up,inputs)
    rows=[{**s,**{k:r[(s['file'],s['title'])] for k,r in lanes.items()}} for s in sorted(sites,key=lambda x:(x['file'],x['line'],x['title']))]
    if inputs!=B.pinned_tests(up,B.PIN,FILES) or binsha!=B.digest(cli):raise ValueError('source changed')
    counts={k:sum(r[k]['status']=='passed' and r[k]['asserted'] for r in rows) for k in lanes}
    doc=dict(upstream=B.PIN,binary_sha256=binsha,suite_sha256={f:hashlib.sha256(s).hexdigest() for f,s in inputs.items()},expected_original_package_version=json.loads(pkg)['version'],expected_package_sha256=hashlib.sha256(pkg).hexdigest(),
             harness_sha256={str(p.relative_to(HERE.parent)):B.digest(p) for p in (Path(__file__).resolve(),HERE/'launcher.cjs',HERE/'graph.mjs',HERE/'literals.cjs',EXPAND,ASSERT,LOAD)},
             scope='19 unmodified declarations; 35 runtime rows. Native process identity and fixture Graph initialization only are adapted. No argv, stdout/stderr/status, version expectations, notifications, workspace roots or watcher logs rewritten.',cases=rows,counts=counts)
    out.write_text(json.dumps(doc,indent=2,ensure_ascii=False)+'\n');print(counts);return counts['reference']==35
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);[p.add_argument(k,type=Path) for k in ('upstream','binary','out')];a=p.parse_args();raise SystemExit(0 if run(a.upstream.resolve(),a.binary.resolve(),a.out.resolve()) else 1)
