"""Exact original registry source bodies, deliberately reference-only native authority."""
import argparse,errno,hashlib,importlib.util,json,os,re,socket,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
V=HERE.parent
LANE=V/'portable_bodies/run.py'
AST=V/'quality/phase16_sites.cjs'
sp=importlib.util.spec_from_file_location('checked',LANE)
base=importlib.util.module_from_spec(sp);sp.loader.exec_module(base)
FILES=('daemon-registry','daemon-bind-failure')
LINES=[59,68,72,83,97,105]
SCOPE='Reference-only arbitrary caller-supplied Node PID/root registry API; native control requires a live held private generation, not caller-created registry records.'
BIND_SCOPE='Reference-only Unix socket bind cleanup. Native actual occupied TCP endpoint failure is separately measured; no fake socket or PID marker parity.'
def unix_probe(root):
    # This proves the intended AF_UNIX environment, not merely an expected
    # rejection that would also happen if all local socket binds were forbidden.
    path=root/'free.sock'
    try:
        with socket.socket(socket.AF_UNIX,socket.SOCK_STREAM) as s:
            s.bind(str(path));s.listen(1)
    except OSError as e:
        return {'valid_free_bind':False,'errno':e.errno,'directory_negative_observed':False}
    path.unlink()
    collision=root/'directory';collision.mkdir()
    with socket.socket(socket.AF_UNIX,socket.SOCK_STREAM) as s:
        try:s.bind(str(collision))
        except OSError as e:
            return {'valid_free_bind':True,'directory_negative_observed':e.errno==errno.EADDRINUSE,'errno':e.errno}
    raise AssertionError('unexpected successful directory bind')
def measure(up):
    paths=(Path(__file__),HERE/'sites.cjs',AST,LANE)
    hashes={str(p.relative_to(V.parent)):base.digest(p)for p in paths}
    inputs=base.pinned_tests(up,base.PIN,FILES)
    def parse(stem,selector,lines=None):
        d={'file':stem+'.test.ts','source':inputs[stem].decode()}
        if lines is not None:d['lines']=lines
        return json.loads(subprocess.check_output(['node',selector,up],input=json.dumps(d).encode()))
    registry=parse(FILES[0],AST,LINES);bind=parse(FILES[1],HERE/'sites.cjs')
    assert len(registry)==6 and sum(c['expect_sites']for c in registry)==16 and len(bind)==1 and bind[0]['expect_sites']==4
    with tempfile.TemporaryDirectory(prefix='cw29-refs-')as tmp:
        root=Path(tmp);probe=unix_probe(root)
        active=registry+(bind if probe['valid_free_bind'] and probe['directory_negative_observed'] else [])
        suites=FILES if len(active)==7 else FILES[:1]
        (root/'node_modules').symlink_to(up/'node_modules');(root/'src').symlink_to(up/'src');(root/'dist').symlink_to(up/'dist')
        tests=root/'__tests__';tests.mkdir()
        for s in suites:(tests/(s+'.test.ts')).write_bytes(inputs[s])
        counts=root/'counts.jsonl'
        (root/'assertions.mjs').write_text("import fs from 'node:fs';import {beforeEach,afterEach,expect} from 'vitest';beforeEach(()=>expect.hasAssertions());afterEach(ctx=>{fs.appendFileSync("+json.dumps(str(counts))+",JSON.stringify([ctx.task.name,expect.getState().assertionCalls])+'\\n')});")
        cfg={'include':['__tests__/*.test.ts'],'setupFiles':['./assertions.mjs'],'maxWorkers':1,'minWorkers':1,'fileParallelism':False,'cache':False,'testTimeout':60000,'hookTimeout':90000}
        (root/'vitest.config.mjs').write_text('export default {test:'+json.dumps(cfg)+'}')
        home=root/'home';home.mkdir();temp=root/'temp';temp.mkdir();out=root/'result.json'
        env={k:v for k,v in os.environ.items()if not k.startswith(('SPANNERCG_','CODEWEAVE_','GIT_','GOOGLE_','CLOUDSDK_'))}
        env.update(HOME=str(home),TMPDIR=str(temp),XDG_CONFIG_HOME=str(home/'cfg'),XDG_CACHE_HOME=str(home/'cache'),SPANNERCG_NO_DAEMON='1',SPANNERCG_TELEMETRY='0',GIT_CONFIG_NOSYSTEM='1',GIT_CONFIG_GLOBAL=os.devnull,NO_COLOR='1')
        pattern='^(?:'+'|'.join(re.escape(c['title'])for c in active)+')$'
        r=subprocess.run(['node',up/'node_modules/vitest/vitest.mjs','run','--root',root,'--config',root/'vitest.config.mjs','--reporter=json','--outputFile',out,'--testNamePattern',pattern,*[str((tests/(n+'.test.ts')).relative_to(root))for n in suites]],cwd=root,env=env,capture_output=True,timeout=140)
        if not out.exists():raise RuntimeError('missing original Vitest receipt')
        data=json.loads(out.read_bytes());results=base.checked_cases(data,r.returncode,(r.stdout+r.stderr).decode(errors='replace'),root,len(active),suites)
        called=list(map(json.loads,counts.read_text().splitlines()))
        assert len(called)==len(active)and len({n for n,_ in called})==len(active)
        for (_,title),v in results.items():
            n=[c for leaf,c in called if title.endswith(' '+leaf)]
            assert len(n)==1 and type(n[0])is int and n[0]>0
            v['assertion_calls']=n[0]
    assert set(results)=={(c['file'],c['title'])for c in active}
    assert inputs==base.pinned_tests(up,base.PIN,FILES)
    assert hashes=={str(p.relative_to(V.parent)):base.digest(p)for p in paths}
    cases=[]
    for c in registry+bind:
        ref=results.get((c['file'],c['title']))
        row={**c,'reference':ref,'rust':None,'native_scope':SCOPE if c['file']=='daemon-registry.test.ts'else BIND_SCOPE}
        if ref is None:row['not_attempted']='host AF_UNIX free bind/directory-collision control unavailable; no fabricated rejection pass'
        cases.append(row)
    return dict(upstream=base.PIN,suites={k+'.test.ts':hashlib.sha256(v).hexdigest()for k,v in inputs.items()},sources=hashes,actual_af_unix_control=probe,reference_only_execution_count=len(active),native_paired=0,cases=cases)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--upstream',required=True,type=Path);p.add_argument('--out',required=True,type=Path);a=p.parse_args()
    d=measure(a.upstream.resolve());a.out.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n')
    print({'reference_executed':d['reference_only_execution_count'],'reference_passed':sum(c['reference'] is not None and c['reference']['status']=='passed'for c in d['cases']),'native_pairs':0})
    if any(c['reference'] and c['reference']['status']!='passed'for c in d['cases']):raise SystemExit(1)
