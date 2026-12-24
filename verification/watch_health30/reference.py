"""Four unchanged original watcher resource-fault bodies, reference-only.

Node fs.watch injection does not execute a native Rust backend or prove a real
OS quota failure. The two already paired disabling-policy cases are not new
site evidence and remain in their prior raw replay.
"""
import argparse,hashlib,importlib.util,json,os,re,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
VER=HERE.parent
LANE=VER/'portable_bodies/run.py'
AST=VER/'quality/phase16_sites.cjs'
S=importlib.util.spec_from_file_location('checked',LANE);base=importlib.util.module_from_spec(S);S.loader.exec_module(base)
LINES=[135,167,211,219]
SCOPE='Reference-only Node fs.watch injected resource faults and callback/partial-coverage policy; native actual resource, observation and recovery are measured independently.'
def measure(up):
    paths=(Path(__file__).resolve(),AST,LANE)
    hashes={str(p.relative_to(VER.parent)):base.digest(p)for p in paths}
    body=base.pinned_tests(up,base.PIN,['watcher'])['watcher']
    selected=json.loads(subprocess.check_output(['node',AST,up],input=json.dumps({'file':'watcher.test.ts','source':body.decode(),'lines':LINES}).encode()))
    assert [(r['line'],r['expect_sites'])for r in selected]==list(zip(LINES,[7,7,2,6]))
    with tempfile.TemporaryDirectory(prefix='cw30-ref-watch-')as tmp:
        t=Path(tmp);(t/'node_modules').symlink_to(up/'node_modules');(t/'src').symlink_to(up/'src');(t/'dist').symlink_to(up/'dist')
        tests=t/'__tests__';tests.mkdir();(tests/'watcher.test.ts').write_bytes(body)
        counts=t/'counts.jsonl'
        (t/'assertions.mjs').write_text("import fs from 'node:fs';import {beforeEach,afterEach,expect} from 'vitest';beforeEach(()=>expect.hasAssertions());afterEach(ctx=>{fs.appendFileSync("+json.dumps(str(counts))+",JSON.stringify([ctx.task.name,expect.getState().assertionCalls])+'\\n')});")
        cfg={'include':['__tests__/watcher.test.ts'],'setupFiles':['./assertions.mjs'],'maxWorkers':1,'minWorkers':1,'fileParallelism':False,'cache':False,'testTimeout':60000,'hookTimeout':90000}
        (t/'vitest.config.mjs').write_text('export default {test:'+json.dumps(cfg)+'}')
        home=t/'home';home.mkdir();temp=t/'temp';temp.mkdir();out=t/'result.json'
        env={k:v for k,v in os.environ.items()if not k.startswith(('GIT_','SPANNERCG_','CODEWEAVE_','GOOGLE_','CLOUDSDK_'))}
        env.update(HOME=str(home),TMPDIR=str(temp),XDG_CONFIG_HOME=str(home/'cfg'),XDG_CACHE_HOME=str(home/'cache'),SPANNERCG_NO_DAEMON='1',SPANNERCG_TELEMETRY='0',SPANNERCG_WORKERS='1',SPANNERCG_KERNEL='0',GIT_CONFIG_NOSYSTEM='1',GIT_CONFIG_GLOBAL=os.devnull,NO_COLOR='1')
        pattern='^(?:'+'|'.join(re.escape(c['title'])for c in selected)+')$'
        p=subprocess.run(['node',up/'node_modules/vitest/vitest.mjs','run','--root',t,'--config',t/'vitest.config.mjs','--reporter=json','--outputFile',out,'--testNamePattern',pattern,'__tests__/watcher.test.ts'],cwd=t,env=env,capture_output=True,timeout=140)
        assert out.is_file(),'missing actual original watcher result'
        results=base.checked_cases(json.loads(out.read_bytes()),p.returncode,(p.stdout+p.stderr).decode(errors='replace'),t,4,('watcher',))
        actual=list(map(json.loads,counts.read_text().splitlines()))
        assert len(actual)==4 and len({name for name,_ in actual})==4
        for (_,title),r in results.items():
            c=[n for name,n in actual if title.endswith(' '+name)];assert len(c)==1 and type(c[0])is int and c[0]>0;r['assertion_calls']=c[0]
    assert set(results)=={(r['file'],r['title'])for r in selected}
    assert body==base.pinned_tests(up,base.PIN,['watcher'])['watcher'] and hashes=={str(p.relative_to(VER.parent)):base.digest(p)for p in paths}
    return {'upstream':base.PIN,'suite_sha256':hashlib.sha256(body).hexdigest(),'sources':hashes,'reference_only_execution_count':4,'native_paired':0,'cases':[{**c,'reference':results[(c['file'],c['title'])],'rust':None,'native_scope':SCOPE}for c in selected]}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--upstream',required=True,type=Path);p.add_argument('--out',required=True,type=Path);a=p.parse_args();d=measure(a.upstream.resolve());a.out.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n');print({'reference_passed':sum(c['reference']['status']=='passed'for c in d['cases']),'native_pairs':0});raise SystemExit(any(c['reference']['status']!='passed'for c in d['cases']))
