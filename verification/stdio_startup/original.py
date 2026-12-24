"""Replay the original startup process declarations with native executable identity only."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

HERE=Path(__file__).resolve().parent
LOAD=HERE.parent/'portable_bodies/run.py'
spec=importlib.util.spec_from_file_location('portable',LOAD)
B=importlib.util.module_from_spec(spec);spec.loader.exec_module(B)
ASSERT=HERE.parent/'task_context/assertions.mjs'
LAUNCHER=HERE.parent/'cli_entrypoints/launcher.cjs'
FILES={'startup-handshake':(11,15),'mcp-startup-orphan':(2,4)}


def sites(up,sources):
    rows=[]
    for name,body in sources.items():
        data={'file':name+'.test.ts','source':body.decode()}
        r=json.loads(subprocess.check_output(['node',HERE/'sites.cjs',up],input=json.dumps(data).encode()))
        assert (len(r),sum(x['expect_sites'] for x in r))==FILES[name], name
        rows+=r
    assert len({(x['file'],x['line'],x['title']) for x in rows})==13
    return rows


def lane(base,up,cli,sources,package,kind):
    root=base/kind;tests=root/'__tests__';tests.mkdir(parents=True)
    (root/'node_modules').symlink_to(up/'node_modules');(root/'src').symlink_to(up/'src')
    if kind=='reference':
        chosen=sources
        (root/'dist').symlink_to(up/'dist')
    else:
        chosen={'mcp-startup-orphan':sources['mcp-startup-orphan']}
        entry=root/'dist/bin/codegraph.js';entry.parent.mkdir(parents=True)
        entry.write_bytes(LAUNCHER.read_bytes())
    for name,body in chosen.items():(tests/(name+'.test.ts')).write_bytes(body)
    (root/'package.json').write_bytes(package)
    shutil.copyfile(ASSERT,root/'assertions.mjs')
    (root/'vitest.config.mjs').write_text('export default '+json.dumps({'test':{'setupFiles':['./assertions.mjs'],'include':['__tests__/**/*.test.ts'],'maxWorkers':1,'minWorkers':1,'fileParallelism':False,'testTimeout':45000,'hookTimeout':90000,'cache':False}}))
    home=root/'home';home.mkdir();tmp=root/'tmp';tmp.mkdir();counts=root/'count.jsonl';result=root/'result.json'
    env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_','GOOGLE_','CLOUDSDK_','GIT_'))}
    env.update(HOME=str(home),TMPDIR=str(tmp),XDG_CACHE_HOME=str(home/'cache'),XDG_CONFIG_HOME=str(home/'config'),GIT_CONFIG_GLOBAL='/dev/null',DO_NOT_TRACK='1',CONTEXT_ASSERTIONS=str(counts),CODEWEAVE_BODY_BINARY=str(cli),SPANNERCG_NO_DAEMON='1',SPANNERCG_TELEMETRY='0',SPANNERCG_WORKERS='1')
    env.setdefault('LLVM_PROFILE_FILE',str(tmp/'coverage-%m-%p.profraw'))
    r=subprocess.run(['node',up/'node_modules/vitest/vitest.mjs','run','--root',root,'--config',root/'vitest.config.mjs','--reporter=json','--outputFile',result],cwd=root,env=env,capture_output=True,timeout=140)
    if not result.exists():raise ValueError('missing Vitest result')
    cases=B.checked_cases(json.loads(result.read_text()),r.returncode,(r.stdout+r.stderr).decode(errors='replace'),base,sum(FILES[k][0] for k in chosen),list(chosen))
    call_rows=[json.loads(line) for line in counts.read_text().splitlines()]
    calls={x['title']:x['calls'] for x in call_rows}
    if len(calls)!=len(call_rows) or set(calls)!={t for _,t in cases}:raise ValueError('assertion receipt mismatch')
    for (_,t),v in cases.items():
        v.update(observed_assertion_calls=calls[t],asserted=calls[t]>0)
        if v['status']=='passed' and not v['asserted']:raise ValueError('unasserted success')
    return cases


def run(up,cli,out):
    commands=B.pinned_tests(up,B.PIN,FILES);binsha=B.digest(cli)
    package=subprocess.check_output(['git','-C',up,'show',B.PIN+':package.json'])
    rows=sites(up,commands)
    with tempfile.TemporaryDirectory() as work:
        lanes={k:lane(Path(work),up,cli,commands,package,k) for k in ('reference','rust')}
    for row in rows:
        key=(row['file'],row['title'])
        row['reference']=lanes['reference'][key]
        row['rust']=lanes['rust'].get(key)
        if row['rust'] is None:row['native_scope']='reference-only JavaScript helper API, not a native process declaration'
    if commands!=B.pinned_tests(up,B.PIN,FILES) or binsha!=B.digest(cli):raise ValueError('source changed')
    counts={k:{'passed':sum(v['status']=='passed' and v['asserted'] for v in m.values()),'actual':len(m)} for k,m in lanes.items()}
    doc={'upstream':B.PIN,'binary_sha256':binsha,'source_sha256':{k:hashlib.sha256(v).hexdigest() for k,v in commands.items()},'package_sha256':hashlib.sha256(package).hexdigest(),'harness_sha256':{str(p.relative_to(HERE.parent)):B.digest(p) for p in (Path(__file__).resolve(),HERE/'sites.cjs',LAUNCHER,ASSERT,LOAD)},'counts':counts,'scope':'Thirteen unchanged declarations, eleven JS helper bodies reference-only and two unmodified native process bodies; executable identity only adapted, no argument or stream rewrite.','cases':rows}
    out.write_text(json.dumps(doc,indent=2,ensure_ascii=False)+'\n');print(counts)
    return counts['reference']['passed']==13

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for k in ('upstream','binary','out'):p.add_argument(k,type=Path)
    a=p.parse_args();raise SystemExit(0 if run(a.upstream.resolve(),a.binary.resolve(),a.out.resolve()) else 1)
