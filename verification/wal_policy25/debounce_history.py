"""Actual old/current process check: explicit CLI interval versus small named batch shortcut."""
import argparse,hashlib,json,os,signal,sqlite3,subprocess,tempfile,time
from pathlib import Path
def run(binary,old):
 with tempfile.TemporaryDirectory()as d:
    p=Path(d);r=p/'project';r.mkdir();a=p/'archive';s=r/'a.ts';s.write_text('export function oldSymbol(){return 1}\n')
    env={**os.environ,'SPANNERCG_NO_WATCH':'0'}
    env.pop('SPANNERCG_WATCH_DEBOUNCE_MS',None)
    if old:env['LLVM_PROFILE_FILE']='/dev/null'
    call=lambda args:json.loads(subprocess.check_output([binary,'--db',a,'--repo','r',*args],env=env,stderr=subprocess.PIPE,timeout=20))
    call(['index',r]);log=p/'watch.log'
    with log.open('wb')as err:
        w=subprocess.Popen([binary,'--db',a,'--repo','r','watch',r,'--debounce-ms','2000','--reconcile-secs','3600'],env=env,stdout=subprocess.DEVNULL,stderr=err)
        def wait(predicate,timeout):
            deadline=time.monotonic()+timeout
            while time.monotonic()<deadline:
                if w.poll() is not None:raise AssertionError(log.read_text()[-1500:])
                if predicate():return True
                time.sleep(.025)
            return False
        def state():
            with sqlite3.connect(a)as db:
                rev=db.execute("select revision from repo where id='r'").fetchone()[0]
                names={x[0]for x in db.execute("select name from node where repo='r'")}
                return rev,names
        try:
            assert wait(lambda:'watch ready' in log.read_text(),12)
            rev,names=state();assert 'oldSymbol'in names and 'newSymbol'not in names
            s.write_text('export function newSymbol(){return 2}\n');start=time.monotonic()
            assert wait(lambda:'newSymbol'in state()[1],7)
            elapsed=round((time.monotonic()-start)*1000)
            fresh,symbols=state();assert rev!=fresh and 'oldSymbol'not in symbols
        finally:
            if w.poll() is None:w.send_signal(signal.SIGTERM)
            w.wait(timeout=6);assert w.returncode==0
    return {'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'elapsed_ms':elapsed,
        'configured_ms':2000,'old_revision':rev,'new_revision':fresh,'observed_symbol_replacement':True}
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for field in ('old-cli','current-cli','out'):p.add_argument('--'+field,type=Path,required=True)
 a=p.parse_args();old=run(a.old_cli.resolve(),True);current=run(a.current_cli.resolve(),False)
 assert old['elapsed_ms']<1400 and current['elapsed_ms']>=1750,(old,current)
 a.out.write_text(json.dumps({'old':old,'current':current,'script_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest()},indent=2)+'\n')
 print(old['elapsed_ms'],current['elapsed_ms'])
