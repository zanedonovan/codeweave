#!/usr/bin/env python3
"""The optional original addon gate and a separately labelled diagnostic import-only repair."""
import argparse, hashlib, json, os, re, subprocess, tempfile, tomllib
from pathlib import Path
H=Path(__file__).resolve().parent
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
STEMS=['kernel-tsjs-parity','kernel-ccpp-parity','kernel-ruby-parity']
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def git(up,*args):return subprocess.check_output(['git','-C',up,*args])
def lane(root,up,nodefile,probe):
    tests=root/'__tests__';tests.mkdir(parents=True)
    (root/'node_modules').symlink_to(up/'node_modules');(root/'src').symlink_to(up/'src')
    for s in STEMS:
        rel='__tests__/'+s+'.test.ts';(root/rel).write_bytes(git(up,'show',PIN+':'+rel))
    (tests/'fixtures').symlink_to(up/'__tests__/fixtures')
    arch=subprocess.check_output(['node','-p',"process.platform+'-'+process.arch"],text=True).strip()
    lib=root/'codegraph-kernel/prebuilds'/arch/'codegraph-kernel.node'
    if nodefile is not None:lib.parent.mkdir(parents=True);lib.symlink_to(nodefile)
    adapter=root/'adapter.mjs';adapter.write_bytes((H/'adapter.mjs').read_bytes());(root/'projection.mjs').write_bytes((H/'projection.mjs').read_bytes())
    # Only the native entry point is swapped in the cross-engine diagnostic.
    aliases=([{'find':'../src/extraction/kernel','replacement':str(adapter)}] if probe else [])
    (root/'audit.mjs').write_text("""import {expect,afterEach,beforeEach} from 'vitest';import{appendFileSync}from'node:fs';
beforeEach(()=>{expect.hasAssertions()});afterEach(()=>{const s=expect.getState();appendFileSync(process.env.QA_ASSERTIONS,JSON.stringify([s.currentTestName,s.assertionCalls])+'\\n');});""")
    config={'resolve':{'alias':aliases},'test':{'include':['__tests__/*.test.ts'],'setupFiles':['./audit.mjs'],'testTimeout':60000,'hookTimeout':90000,'maxWorkers':1,'minWorkers':1,'fileParallelism':False}}
    (root/'vitest.config.mjs').write_text('export default '+json.dumps(config))
    env={k:v for k,v in os.environ.items() if not k.startswith(('SPANNERCG_','CODEGRAPH_'))}
    env.update(HOME=str(root/'home'),TMPDIR=str(root/'temp'),QA_ASSERTIONS=str(root/'counts.jsonl'),QA_FACTS=str(root/'facts.jsonl'),NO_COLOR='1')
    (root/'home').mkdir();(root/'temp').mkdir()
    if probe:env['CODEWEAVE_BODY_BINARY']=str(probe)
    if nodefile:env['SPANNERCG_KERNEL_PATH']=str(lib)
    cmd=['node',up/'node_modules/vitest/vitest.mjs','run','--root',root,'--config',root/'vitest.config.mjs','--reporter=json','--outputFile',root/'out.json']
    res=subprocess.run(cmd,cwd=root,env=env,capture_output=True,timeout=240)
    out=json.loads((root/'out.json').read_text())
    assert len(out['testResults'])==3 and not out.get('numRuntimeErrorTestSuites') and not out.get('unhandledErrors') and not re.search(r'unhandled rejection|uncaught exception|unhandled errors',(res.stdout+res.stderr).decode(errors='replace'),re.I)
    countfile=root/'counts.jsonl';entries=[json.loads(row)for row in countfile.read_text().splitlines()]if countfile.exists()else [];counts={title.replace(' > ',' '):n for title,n in entries};assert len(entries)==len(counts)
    rows=[]
    for group in out['testResults']:
        assert not group.get('message') and not group.get('errors'),group.get('message')
        for r in group['assertionResults']:
            title=r['fullName'];status=r['status'];n=counts.get(title,0)
            if status=='passed':assert n>0,(title,counts)
            msgs=r.get('failureMessages',[]);reason=None
            if status=='failed':
                assert msgs and not any('TRANSPORT_FAILURE' in v for v in msgs),msgs[:1]
                reason=next(s for s in msgs[0].splitlines() if s.strip()).strip()[:320]
            rows.append(dict(file=Path(group['name']).name,title=title,status=status,observed_assertions=n,failure=reason))
    assert len(rows)==len(set((r['file'],r['title']) for r in rows))==31,len(rows)
    assert (res.returncode==0)==(not any(r['status']=='failed' for r in rows)),res.stderr[-250:]
    return rows
def run(up,probe,patched,issues,patch,output,attest):
    assert git(up,'rev-parse','HEAD').decode().strip()==PIN and git(up,'diff',PIN,'--','__tests__','src','codegraph-kernel')==b''
    assert git(up,'ls-files','--others','--exclude-standard','--','__tests__','src','codegraph-kernel')==b''
    err=json.loads(issues.read_text());assert len(err['diagnostics'])==14 and err['patch_sha256']==sha(patch)
    assert all(x['rustc']=='E0433' and x['unresolved']=='env' for x in err['diagnostics'])
    assert err['lock_sha256']==sha(up/'codegraph-kernel/Cargo.lock')
    att=json.loads(attest.read_text());assert att['original_compile_success'] is False and att['patched_addon_sha256']==sha(patched) and att['patch_sha256']==sha(patch)
    lock=tomllib.loads((up/'codegraph-kernel/Cargo.lock').read_text())
    archives={d['name']+'-'+d['version']+'.crate':d['checksum'] for d in lock['package'] if 'source' in d}
    assert len(archives)==att['registry_count']==73 and archives==att['registry_sha256']
    assert att['upstream_commit']==PIN and att['upstream_crate_tree']==git(up,'rev-parse',PIN+':codegraph-kernel').decode().strip()
    assert att['diagnostics']==err['diagnostics'] and att['lock_sha256']==err['lock_sha256']
    compiler_log=attest.parent/'original-compiler.txt';assert sha(compiler_log)==att['compiler_diagnostics_sha256']
    assert all(git(up,'show',PIN+':codegraph-kernel/'+x['source']).decode().splitlines()[x['line']-1].count('or_else(|_| env::var(')==1 for x in err['diagnostics'])
    contract=json.loads(subprocess.check_output(['node','-e','console.log(JSON.stringify(require(process.argv[1]).contractInfo()))',patched]))
    assert contract==att['contract'] and contract['abiVersion']==2 and {'typescript','c','cpp','ruby'}<=set(contract['languages'])
    with tempfile.TemporaryDirectory() as w:
        w=Path(w);empty=lane(w/'unmodified',up,None,None);diag=lane(w/'patched',up,patched,None);port=lane(w/'native',up,patched,probe)
        facts=[json.loads(line)for line in (w/'native/facts.jsonl').read_text().splitlines()];assert len(facts)==31 and len({(f['path'],f['input_sha256']) for f in facts})==31
    def tally(rows):return {s:sum(r['status']==s for r in rows)for s in ('passed','failed','pending','skipped')}
    assert all(r['status'] in ['pending','skipped'] and r['observed_assertions']==0 for r in empty)
    assert {(r['file'],r['title'])for r in empty}=={(r['file'],r['title'])for r in diag}=={(r['file'],r['title'])for r in port}
    assert all(r['status'] not in ['pending','skipped'] for r in diag+port)
    data=dict(upstream=PIN,upstream_package_lock_sha256=sha(up/'package-lock.json'),upstream_fixture_tree=git(up,'rev-parse',PIN+':__tests__/fixtures').decode().strip(),original_conditional_raw_eligible=31,original_conditional_raw_measured=0,original_unchanged=tally(empty),patched_reference=tally(diag),diagnostic_rust_with_independent_wasm=tally(port),assertion_calls={s:sum(r['observed_assertions']for r in rows) for s,rows in [('unchanged',empty),('patched_diagnostic',diag),('rust_diagnostic',port)]},lock_sha256=err['lock_sha256'],patch_sha256=sha(patch),patched_addon_sha256=sha(patched),attestation_sha256=sha(attest),binary_sha256=sha(probe),source_sha256={s:sha(up/f'__tests__/{s}.test.ts')for s in STEMS},harness_sha256={v:sha(H/v) for v in ['run.py','adapter.mjs','projection.mjs']},supplementary_facts=facts,supplementary_fact_equal={p:sum(r[p]['equal']for r in facts)for p in ['raw_fields','two_storage_defaults']},rows={'gated_unchanged':empty,'import_only_patch':diag,'rust_vs_real_wasm':port})
    output.write_text(json.dumps(data,indent=2)+'\n');print(*(data[k]for k in ('original_unchanged','patched_reference','diagnostic_rust_with_independent_wasm')))
if __name__=='__main__':
    a=argparse.ArgumentParser()
    for k in ('up','probe','patched','issues','patch','output','attest'):a.add_argument(k,type=Path)
    opt=a.parse_args();run(*(getattr(opt,k).resolve() for k in ('up','probe','patched','issues','patch','output','attest')))
