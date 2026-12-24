#!/usr/bin/env python3
"""Replay all seven whole pinned original Git hooks bodies against real Git and CLI."""
import argparse,hashlib,importlib.util,json,os,re,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
V=HERE.parent
LANE=V/'portable_bodies/run.py'
AST=V/'quality/phase16_sites.cjs'
sp=importlib.util.spec_from_file_location('checked',LANE)
base=importlib.util.module_from_spec(sp);sp.loader.exec_module(base)
SUITE='git-hooks'
LINES=[50,68,78,90,102,116,129]
def measure(up,cli):
    cli_hash=base.digest(cli)
    source_paths=(Path(__file__),HERE/'adapter.mjs',LANE,AST)
    source_hashes={str(x.relative_to(V.parent)):base.digest(x)for x in source_paths}
    pin=base.pinned_tests(up,base.PIN,[SUITE]);src=pin[SUITE]
    cases=json.loads(subprocess.check_output(['node',AST,up],input=json.dumps({
        'file':SUITE+'.test.ts','source':src.decode(),'lines':LINES}).encode()))
    if len(cases)!=7 or sum(x['expect_sites']for x in cases)!=25:
        raise ValueError('incomplete pinned assertion census')
    pattern='^(?:'+'|'.join(re.escape(x['title']) for x in cases)+')$'
    def lane(root,native):
        root.mkdir();(root/'node_modules').symlink_to(up/'node_modules');(root/'src').symlink_to(up/'src')
        dest=root/'__tests__'/(SUITE+'.test.ts');dest.parent.mkdir();dest.write_bytes(src)
        adapter=root/'adapter.mjs';adapter.write_bytes((HERE/'adapter.mjs').read_bytes())
        aliases=[{'find':'../src/sync/git-hooks','replacement':str(adapter)}]if native else []
        counts=root/'counts.jsonl'
        (root/'assertions.mjs').write_text("import fs from 'node:fs';import {beforeEach,afterEach,expect} from 'vitest';beforeEach(()=>expect.hasAssertions());afterEach(ctx=>{fs.appendFileSync("+json.dumps(str(counts))+",JSON.stringify([ctx.task.name,expect.getState().assertionCalls])+'\\n')});")
        cfg={'include':[str(dest.relative_to(root))],'setupFiles':['./assertions.mjs'],'maxWorkers':1,'minWorkers':1,'fileParallelism':False,'cache':False,'testTimeout':60000,'hookTimeout':90000}
        (root/'vitest.config.mjs').write_text('export default {resolve:{alias:'+json.dumps(aliases)+'},test:'+json.dumps(cfg)+'}')
        home=root/'home';home.mkdir();temp=root/'temp';temp.mkdir();out=root/'result.json'
        env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEWEAVE_','GIT_'))}
        env.update(HOME=str(home),TMPDIR=str(temp),XDG_CONFIG_HOME=str(home),XDG_CACHE_HOME=str(home/'cache'),GIT_CONFIG_NOSYSTEM='1',GIT_CONFIG_GLOBAL=os.devnull,NO_COLOR='1',CODEWEAVE_BODY_BINARY=str(cli),VITE_USER_NODE_ENV='test')
        r=subprocess.run(['node',up/'node_modules/vitest/vitest.mjs','run','--root',root,'--config',root/'vitest.config.mjs','--reporter=json','--outputFile',out,'--testNamePattern',pattern,str(dest.relative_to(root))],cwd=root,env=env,capture_output=True,timeout=320)
        if not out.exists():raise RuntimeError('missing Vitest report: '+r.stderr.decode()[-1500:])
        data=json.loads(out.read_text());results=base.checked_cases(data,r.returncode,(r.stderr+r.stdout).decode(errors='replace'),root,7,[SUITE])
        rows=list(map(json.loads,counts.read_text().splitlines()))
        if len(rows)!=7 or len({n for n,_ in rows})!=7:raise ValueError('lost observed matcher counts')
        for (_,name),result in results.items():
            n=[c for leaf,c in rows if name.endswith(' '+leaf)]
            if len(n)!=1:raise ValueError('ambiguous observed title')
            result['assertion_calls']=n[0]
            if n[0]==0 and result['status']=='passed':raise ValueError('unasserted pass')
        for suite in data['testResults']:
            if Path(suite['name']).resolve()!=dest.resolve():raise ValueError('wrong suite path')
            for item in suite['assertionResults']:
                if item['status']!='failed':continue
                result=results[(SUITE+'.test.ts',item['fullName'])]
                msg=item['failureMessages'][0]
                frames=re.findall(rf"^\s*at [^\n]*?[/\\]__tests__[/\\]{re.escape(SUITE+'.test.ts')}:(\d+):(\d+)\)?\s*$",msg,re.M)
                if frames:result['first_source_frame']={'file':SUITE+'.test.ts','line':int(frames[0][0]),'column':int(frames[0][1])}
                result['failure_count']=len(item['failureMessages'])
                # Errors from native calls might include absolute path locations;
                # use first diagnostic only and never persist actual payloads.
                result['failure']=result['failure'].replace(str(root),'$FIXTURE').replace(str(cli),'$CLI')
                # Never serialize a generated owner token or runtime binding.
                result['failure']=re.sub(r'(?<=codeweave-git-owner )[A-Za-z0-9_-]+','<binding>',result['failure'])
        return results
    with tempfile.TemporaryDirectory() as work:
        w=Path(work);a=lane(w/'reference',False);b=lane(w/'native',True)
    keys={(Path(x['file']).name,x['title'])for x in cases}
    if a.keys()!=keys or b.keys()!=keys or base.pinned_tests(up,base.PIN,[SUITE])!=pin:raise ValueError('source/execution identity mismatch')
    if base.digest(cli)!=cli_hash:raise ValueError('CLI changed during replay')
    if source_hashes!={str(x.relative_to(V.parent)):base.digest(x)for x in source_paths}:raise ValueError('adapter/driver changed during replay')
    return dict(upstream=base.PIN,binary_sha256=cli_hash,
        sources=source_hashes,
        suites={SUITE+'.test.ts':hashlib.sha256(src).hexdigest()},
        cases=[{**x,'reference':a[Path(x['file']).name,x['title']],'rust':b[Path(x['file']).name,x['title']]}for x in cases])
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('upstream','cli','out'):p.add_argument('--'+n,required=True,type=Path)
    opt=p.parse_args();d=measure(opt.upstream.resolve(),opt.cli.resolve())
    opt.out.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n')
    for k in ('reference','rust'):print(k,sum(1 for c in d['cases'] if c[k]['status']=='passed'),'/7 selected')
    for r in d['cases']:
        if any(r[k]['status']!='passed' for k in ('reference','rust')):print(r['line'],r['title'],r['reference'],r['rust'])
    if any(c['reference']['status']!='passed' for c in d['cases']):raise SystemExit(1)
