"""Measure the pinned original JavaScript QueryPool suite, explicitly reference-only."""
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
SELECTOR=HERE.parent/'stdio_startup/sites.cjs'
FILES={'query-pool':{70:2,74:1,77:5,87:1,94:2,118:1,127:5,148:3,163:2,173:2,183:4,200:1}}


def run(up,out):
    sources=B.pinned_tests(up,B.PIN,FILES);name='query-pool';body=sources[name]
    package=subprocess.check_output(['git','-C',up,'show',B.PIN+':package.json'])
    rows=json.loads(subprocess.check_output(['node',SELECTOR,up],input=json.dumps({'file':name+'.test.ts','source':body.decode()}).encode()))
    assert {r['line']:r['expect_sites'] for r in rows}==FILES[name] and len(rows)==12
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);tests=base/'__tests__';tests.mkdir();(tests/(name+'.test.ts')).write_bytes(body)
        (base/'node_modules').symlink_to(up/'node_modules');(base/'src').symlink_to(up/'src');(base/'package.json').write_bytes(package)
        shutil.copyfile(ASSERT,base/'assertions.mjs')
        (base/'vitest.config.mjs').write_text('export default '+json.dumps({'test':{'setupFiles':['./assertions.mjs'],'include':['__tests__/**/*.test.ts'],'maxWorkers':1,'minWorkers':1,'fileParallelism':False,'testTimeout':45000,'hookTimeout':90000,'cache':False}}))
        home=base/'home';home.mkdir();tmp=base/'tmp';tmp.mkdir();counts=base/'count.jsonl';result=base/'result.json'
        env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_','GOOGLE_','CLOUDSDK_','GIT_'))}
        env.update(HOME=str(home),TMPDIR=str(tmp),XDG_CACHE_HOME=str(home/'cache'),XDG_CONFIG_HOME=str(home/'config'),GIT_CONFIG_GLOBAL='/dev/null',DO_NOT_TRACK='1',CONTEXT_ASSERTIONS=str(counts),SPANNERCG_NO_DAEMON='1',SPANNERCG_TELEMETRY='0')
        r=subprocess.run(['node',up/'node_modules/vitest/vitest.mjs','run','--root',base,'--config',base/'vitest.config.mjs','--reporter=json','--outputFile',result],cwd=base,env=env,capture_output=True,timeout=140)
        if not result.exists():raise ValueError('missing Vitest result')
        cases=B.checked_cases(json.loads(result.read_text()),r.returncode,(r.stdout+r.stderr).decode(errors='replace'),base,12,[name])
        observed=[json.loads(line) for line in counts.read_text().splitlines()];calls={x['title']:x['calls'] for x in observed}
        assert len(calls)==len(observed) and set(calls)=={t for _,t in cases}
        for row in rows:
            evidence=cases[(row['file'],row['title'])];evidence.update(observed_assertion_calls=calls[row['title']],asserted=calls[row['title']]>0)
            if evidence['status']=='passed' and not evidence['asserted']:raise ValueError('unasserted success')
            row['reference']=evidence;row['rust']=None;row['native_scope']='reference-only JavaScript fake-worker/coercion API; no native ABI claim'
    assert sources==B.pinned_tests(up,B.PIN,FILES)
    passed=sum(r['reference']['status']=='passed' and r['reference']['asserted'] for r in rows)
    d={'upstream':B.PIN,'source_sha256':hashlib.sha256(body).hexdigest(),'package_sha256':hashlib.sha256(package).hexdigest(),'harness_sha256':{str(p.relative_to(HERE.parent)):B.digest(p) for p in (Path(__file__).resolve(),SELECTOR,ASSERT,LOAD)},'counts':{'reference_passed':passed,'reference_actual':12,'native_actual':0},'scope':'Actual unchanged original JavaScript suite, not a paired native gate. No denominator padding; production native queue tested by actual HTTP/SDK controls.','cases':rows}
    out.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n');print(d['counts']);return passed==12

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('out',type=Path);a=p.parse_args();raise SystemExit(0 if run(a.upstream.resolve(),a.out.resolve()) else 1)
