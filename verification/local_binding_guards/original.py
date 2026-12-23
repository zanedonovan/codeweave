#!/usr/bin/env python3
"""Actual unmodified reference helper cases. Never synthesize a corresponding native mock score."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
PIN = '0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
SITES = {
    'resolution.test.ts': [48,184,245,307,419,433,447,496,1576,1587,1600,1648,1659,1772,1804,1863,1891,2153,2180],
    'php-property-receiver-resolution.test.ts': [313],
    'extraction.test.ts': [6857,6862,6866],
}

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def select(upstream):
    def git(*args):
        return subprocess.check_output(['git','-C',upstream,*args])
    assert git('rev-parse','HEAD').decode().strip()==PIN
    assert git('diff',PIN,'--','src','__tests__')==b''
    assert git('ls-files','--others','--exclude-standard','--','src','__tests__')==b''
    source={}
    expected={}
    for file, lines in SITES.items():
        b=git('show',PIN+':__tests__/'+file)
        assert b==(upstream/'__tests__'/file).read_bytes()
        source[file]=b
        req={'file':file,'source':b.decode(),'lines':lines}
        rows=json.loads(subprocess.check_output(['node',ROOT/'verification/quality/phase16_sites.cjs',upstream],
                                               input=json.dumps(req).encode()))
        assert sorted(r['line']for r in rows)==lines and all(r['condition'] is None and r['parameter_origin'] is None for r in rows)
        for r in rows:
            expected[file,r['title']]=r
    assert len(expected)==23 and sum(r['expect_sites']for r in expected.values())==42
    return source,expected

def run(upstream,out):
    sources,expected=select(upstream)
    with tempfile.TemporaryDirectory() as work:
        root=Path(work)
        tests=root/'__tests__'
        tests.mkdir()
        (root/'node_modules').symlink_to(upstream/'node_modules')
        (root/'src').symlink_to(upstream/'src')
        (tests/'fixtures').symlink_to(upstream/'__tests__/fixtures')
        for file,b in sources.items():
            (tests/file).write_bytes(b)
        (root/'setup.mjs').write_text("""import {beforeEach,afterEach,expect} from 'vitest';import{appendFileSync}from'node:fs';
beforeEach(()=>{expect.hasAssertions()});afterEach(()=>{const s=expect.getState();appendFileSync(process.env.QA_ASSERTIONS,JSON.stringify([s.currentTestName,s.assertionCalls])+'\\n');});""")
        cfg={'test':{'include':['__tests__/*.test.ts'],'setupFiles':['./setup.mjs'],'maxWorkers':1,'minWorkers':1,'fileParallelism':False,'testTimeout':55000,'hookTimeout':90000}}
        (root/'vitest.config.mjs').write_text('export default '+json.dumps(cfg))
        (root/'home').mkdir();(root/'tmp').mkdir()
        env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEGRAPH_'))}
        env.update(HOME=str(root/'home'),TMPDIR=str(root/'tmp'),XDG_CONFIG_HOME=str(root/'home'),SPANNERCG_KERNEL='0',SPANNERCG_NO_DAEMON='1',SPANNERCG_NO_WATCH='1',SPANNERCG_WORKERS='1',NO_COLOR='1',QA_ASSERTIONS=str(root/'counts.jsonl'))
        pattern='^(?:'+'|'.join(re.escape(t)for _,t in expected)+')$'
        result=subprocess.run(['node',upstream/'node_modules/vitest/vitest.mjs','run','--root',root,'--config',root/'vitest.config.mjs','--reporter=json','--outputFile',root/'out.json','--testNamePattern',pattern,*['__tests__/'+n for n in sources]],cwd=root,env=env,capture_output=True,timeout=240)
        assert (root/'out.json').exists(),result.stderr[-2000:]
        raw=json.loads((root/'out.json').read_text())
        counts=dict(json.loads(line)for line in (root/'counts.jsonl').read_text().splitlines())
        rows=[]
        for suite in raw['testResults']:
            assert not suite.get('message') and not suite.get('errors'),suite.get('message')
            file=Path(suite['name']).name
            for r in suite['assertionResults']:
                k=file,r['fullName']
                if k not in expected:
                    assert r['status'] in ['pending','skipped','todo']
                    continue
                actual=counts.get(' > '.join([*r['ancestorTitles'],r['title']]),0)
                assert r['status']=='passed' and actual>0,(k,r.get('failureMessages'),actual)
                reason='No native injected matcher/context/confidence/memo API' if file!='extraction.test.ts'else 'Lexical-only reference helper; public native indexed-path admission is a different contract'
                rows.append(dict(**expected[k],reference={'status':'passed','observed_assertion_calls':actual,'asserted':True},
                                 native=None,phase='reference_only',reason=reason))
        assert result.returncode==0 and len(counts)==len(rows)==len(expected) and {(r['file'],r['title'])for r in rows}==set(expected)
    data={'upstream':PIN,'source_sha256':{k:hashlib.sha256(v).hexdigest()for k,v in sources.items()},'selector_sha256':sha(ROOT/'verification/quality/phase16_sites.cjs'),'harness_sha256':sha(Path(__file__)), 'declarations':23,'static_expect_sites':42,'actual_assertion_calls':sum(r['reference']['observed_assertion_calls']for r in rows),'paired_native':0,'cases':sorted(rows,key=lambda r:(r['file'],r['line']))}
    out.write_text(json.dumps(data,indent=2)+'\n')

if __name__=='__main__':
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('upstream',type=Path);ap.add_argument('output',type=Path);p=ap.parse_args();run(p.upstream.resolve(),p.output.resolve())
