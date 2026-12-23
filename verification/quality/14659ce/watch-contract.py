"""Replay the same historical watcher assertion on two Linux CLIs. No outcomes are substituted."""
import argparse, hashlib, json, os, signal, subprocess, sys, tempfile, time
from pathlib import Path

def sha(path):
    with path.open('rb') as f: return hashlib.file_digest(f,'sha256').hexdigest()
def need(x,reason):
    if not x: raise RuntimeError(reason)
def wait(fn):
    stop=time.monotonic()+12
    while time.monotonic()<stop:
        if fn():return
        time.sleep(.04)
    raise RuntimeError('observation deadline')
def stage(cli,home):
    t=home; root=t/'checkout';root.mkdir(); db=t/'archive.sqlite';env=dict(os.environ,SPANNERCG_NO_WATCH='0',SPANNERCG_FORCE_WATCH='0')
    prefix=[str(cli),'--db',str(db),'--repo','scope']
    def cmd(*a):return json.loads(subprocess.check_output([*prefix,*a],env=env,stderr=subprocess.PIPE,timeout=12))
    def names(name):return sorted(n['filePath'] for n in cmd('query',name)['nodes'] if n['name']==name)
    api=root/'api.ts';api.write_text('export function oldSymbol(){return 1}\n');alias=t/'outside.ts';os.link(api,alias);log=t/'watch.log'
    with log.open('wb') as err:
        proc=subprocess.Popen([*prefix,'watch',str(root),'--debounce-ms','75','--reconcile-secs','3600'],stdout=subprocess.DEVNULL,stderr=err,env=env)
        try:
            wait(lambda:'watch ready' in log.read_text()); initial=cmd('status')['revision']
            alias.write_text('export function viaAlias(){return 2}\n')
            need(names('oldSymbol')==['api.ts'] and not names('viaAlias') and cmd('status')['revision']==initial,'out-of-scope edit unexpectedly visible')
            (root/'entry.ts').write_text("import {viaAlias} from './api';\nexport function realCaller(){return viaAlias()}\n")
            (root/'decoy.ts').write_text('export function realCaller(){return 42}\n')
            wait(lambda:names('realCaller')==['decoy.ts','entry.ts'] and cmd('status')['revision']!=initial)
            scoped=cmd('status')['revision']
            need(names('oldSymbol')==['api.ts'] and not names('viaAlias') and cmd('writer-status')['writerActive'],'scoped event read an unnotified file or inactive writer')
        finally:
            if proc.poll() is None:proc.send_signal(signal.SIGTERM)
            try:ret=proc.wait(timeout=10)
            except subprocess.TimeoutExpired:proc.kill();proc.wait();raise
            need(ret==0,'watcher exit')
    need(not cmd('writer-status')['writerActive'],'lease retained')
    cmd('sync',str(root));node=[n for n in cmd('query','viaAlias')['nodes'] if n['name']=='viaAlias' and n['filePath']=='api.ts'];need(len(node)==1 and not names('oldSymbol'),'explicit full sync did not recover file')
    call=cmd('callers',node[0]['id']);ids={e['from']['id'] for e in call['edges'] if e['kind']=='calls' and e['to']=={'id':node[0]['id'],'repo':'scope'} and e['from']['repo']=='scope'}
    callers=sorted((n['filePath'],n['name']) for n in call['nodes'] if n['id'] in ids)
    need(callers==[('entry.ts','realCaller')] and not call['truncated'],'wrong full recovery callers')
    return dict(observed_scoped_files=['decoy.ts','entry.ts'],outside_symbol_absent_after_scoped_change=True,full_sync_symbol='api.ts::viaAlias',after_full_callers=callers,distinct_revisions=len({initial,scoped,cmd('status')['revision']})==3)
def main():
    p=argparse.ArgumentParser();[p.add_argument(k,type=Path) for k in ('old','new','original_control','out')];a=p.parse_args()
    with tempfile.TemporaryDirectory() as work:
        t=Path(work);d={}
        needle='until(lambda:"viaAlias" in names("viaAlias") and revision()!=old)';lines=a.original_control.read_text().splitlines();need(sum(needle in s for s in lines)==1,'historical assertion changed')
        for side,cli in [('previous',a.old.resolve()),('candidate',a.new.resolve())]:
            out=t/(side+'.json');env=dict(os.environ)
            if side=='previous':env['LLVM_PROFILE_FILE']='/dev/null'
            x=subprocess.run([sys.executable,'-B',a.original_control.resolve(),'--cli',cli,'--out',out],env=env,capture_output=True,text=True,timeout=50)
            if side=='previous':
                need(x.returncode==0 and out.exists(),'previous product did not pass historical control')
                record=json.loads(out.read_bytes());need(record['binary_sha256']==sha(cli) and record['noncalling_decoy_excluded']=='decoy.ts','invalid baseline')
                d[side]=dict(binary_sha256=sha(cli),exit=x.returncode,status='passed',observed=record)
            else:
                need(x.returncode!=0 and not out.exists() and needle in x.stderr and 'deadline waiting for <lambda>' in x.stderr,'candidate failure was not the known historical assertion')
                d[side]=dict(binary_sha256=sha(cli),exit=x.returncode,status='failed',first_failed_observation=needle,line=next(i for i,s in enumerate(lines,1) if needle in s))
        fresh=t/'scoped';fresh.mkdir()
        d['same_candidate_separate_source_control']=stage(a.new.resolve(),fresh)
        d.update(historical_script_sha256=sha(a.original_control),runner_sha256=sha(Path(__file__)),scope='Historical authored notification assertion stays red. This comparison is not an unchanged upstream body and supplies no raw-pass credit.')
        a.out.write_text(json.dumps(d,indent=2)+'\n')
if __name__=='__main__':main()
