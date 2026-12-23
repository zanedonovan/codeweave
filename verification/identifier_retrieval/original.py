"""Replay three unchanged suites. RPC text is not reformatted to satisfy Markdown assertions."""
import argparse,hashlib,importlib.util,json,os,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
LOAD=HERE.parent/'portable_bodies/run.py'
spec=importlib.util.spec_from_file_location('portable',LOAD);B=importlib.util.module_from_spec(spec);spec.loader.exec_module(B)
SCANNER=HERE.parent/'file_views/sites.cjs'
ASSERT=HERE.parent/'task_context/assertions.mjs'
FILES={'identifier-segments':[18,23,28,33,40,48,54,59,65,75,81,87,92,97,102,107],'field-name-retrieval':[89,103],'explore-nl-stopword-collision':[109,120,128]}
def lane(base,up,cli,probe,sources,kind):
    root=base/kind;tests=root/'__tests__';tests.mkdir(parents=True)
    (root/'node_modules').symlink_to(up/'node_modules');(root/'src').symlink_to(up/'src')
    for f,s in sources.items():(tests/(f+'.test.ts')).write_bytes(s)
    shutil.copyfile(ASSERT,root/'assertions.mjs');aliases=[]
    if kind!='reference':
        shutil.copyfile(HERE/'adapter.mjs',root/'adapter.mjs');aliases=[{'find':k,'replacement':str(root/'adapter.mjs')} for k in ['../src/index','../src/mcp/tools','../src/search/identifier-segments']]
    (root/'vitest.config.mjs').write_text('export default '+json.dumps({'resolve':{'alias':aliases},'test':{'setupFiles':['./assertions.mjs'],'include':['__tests__/*.test.ts'],'maxWorkers':1,'minWorkers':1,'testTimeout':45000,'hookTimeout':90000,'cache':False}}))
    home=root/'home';home.mkdir();tmp=root/'tmp';tmp.mkdir();counts=root/'count.jsonl';result=root/'result.json'
    env=dict(os.environ,HOME=str(home),TMPDIR=str(tmp),XDG_CACHE_HOME=str(home/'cache'),XDG_CONFIG_HOME=str(home/'config'),CONTEXT_ASSERTIONS=str(counts),CODEWEAVE_BODY_BINARY=str(cli),LEX_TRACE=str(root/'trace.jsonl'),LEX_PROBE=str(probe),LEX_MODE=kind,SPANNERCG_KERNEL='0',SPANNERCG_NO_DAEMON='1',SPANNERCG_NO_WATCH='1',SPANNERCG_WORKERS='1',NO_COLOR='1')
    env.setdefault('LLVM_PROFILE_FILE',str(tmp/'coverage-%m-%p.profraw'))
    r=subprocess.run(['node',up/'node_modules/vitest/vitest.mjs','run','--root',root,'--config',root/'vitest.config.mjs','--reporter=json','--outputFile',result],cwd=root,env=env,capture_output=True,timeout=240)
    if not result.exists():raise ValueError(r.stderr.decode()[-1500:])
    cases=B.checked_cases(json.loads(result.read_text()),r.returncode,(r.stdout+r.stderr).decode(errors='replace'),base,21,list(FILES))
    records=[json.loads(s) for s in counts.read_text().splitlines()];c={a['title']:a['calls'] for a in records}
    if len(c)!=len(records) or set(c)!={title for file,title in cases}:raise ValueError('incomplete assertion observations')
    for (_,title),d in cases.items():
        d.update(observed_assertion_calls=c[title],asserted=c[title]>0)
        if d['status']=='passed' and not d['asserted']:raise ValueError('unasserted success')
    observations=[] if kind=='reference' else [json.loads(x) for x in (root/'trace.jsonl').read_text().splitlines()]
    return cases,observations
def exact_typed_controls(rows):
    byq={r['query']:r for r in rows}
    qs=['profileInfo isTrialEligible quotaInfo billingMethod','getBillingMethod','how does the upgrade flow check the latest version','check drain fire','runUpgrade']
    if set(byq)!=set(qs) or len(rows)!=5:raise ValueError('incomplete original-fixture stdio observations')
    field=byq[qs[0]]['roots']
    checks={
        'exact fixture paths contain real definer':{('controller/profileController.js','getProfileInfoV2'),('controller/profileController.js','loadQuotaInfo'),('service/billing.js','getBillingMethod')}<={(n['file'],n['name']) for n in field if n['line']>0},
        'exact named symbol first':byq[qs[1]]['roots'][0]['name']=='getBillingMethod',
        'prose outranks incidental namesake':byq[qs[2]]['roots'][0]['file']=='src/upgrade/updater.ts',
        'ordinary sibling bag remains first':byq[qs[3]]['roots'][0]['file']=='src/db/valve.ts',
        'shape precise identified':byq[qs[4]]['roots'][0]['name']=='runUpgrade',
    }
    return checks
def run(up,cli,probe,out):
    inputs=B.pinned_tests(up,B.PIN,FILES);bins=[B.digest(x) for x in (cli,probe)]
    sites=json.loads(subprocess.check_output(['node',SCANNER,up],input=json.dumps({f+'.test.ts':s.decode() for f,s in inputs.items()}).encode()))
    assert all([r['line'] for r in sites if r['file']==f+'.test.ts']==lines for f,lines in FILES.items()) and sum(r['expect_sites'] for r in sites)==44
    with tempfile.TemporaryDirectory() as w:
        lanes={kind:lane(Path(w),up,cli,probe,inputs,kind) for kind in ['reference','default','retained']}
    data={k:v[0] for k,v in lanes.items()}
    typed={mode:exact_typed_controls(lanes[mode][1]) for mode in ('default','retained')}
    fixtures=lambda mode:{r['query']:r['source_sha256'] for r in lanes[mode][1]}
    if fixtures('default')!=fixtures('retained'):raise ValueError('different published fixture bytes')
    rows=[{**site,**{kind:results[(site['file'],site['title'])] for kind,results in data.items()}} for site in sites]
    assert bins==[B.digest(x) for x in (cli,probe)] and inputs==B.pinned_tests(up,B.PIN,FILES)
    result=dict(upstream=B.PIN,binary_sha256=bins[0],probe_sha256=bins[1],suite_sha256={f:hashlib.sha256(s).hexdigest() for f,s in inputs.items()},harness_sha256={str(p.relative_to(HERE.parent)):B.digest(p) for p in (Path(__file__).resolve(),HERE/'adapter.mjs',ASSERT,SCANNER,LOAD)},scope='16 real library operations; 5 through real stdio default SDK (text verbatim). Retention is an explicit separate lane.',cases=rows,exact_fixture_observations={k:lanes[k][1] for k in ('default','retained')},typed_controls=typed,counts={mode:sum(r[mode]['status']=='passed' and r[mode]['asserted'] for r in rows) for mode in data})
    out.write_text(json.dumps(result,indent=2)+'\n');print(result['counts'],typed)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);[p.add_argument(k,type=Path) for k in ('upstream','binary','identifier_words','out')];a=p.parse_args();run(a.upstream.resolve(),a.binary.resolve(),a.identifier_words.resolve(),a.out.resolve())
