#!/usr/bin/env python3
"""Real Linux directory notification counterfactual, writer contention and precise caller control."""
import argparse,hashlib,json,os,signal,subprocess,sys,tempfile,time
from pathlib import Path

def require(condition,reason):
    if not condition:raise RuntimeError(reason)
def until(fn,secs=8):
    wait=time.monotonic()+secs
    while time.monotonic()<wait:
        value=fn()
        if value:return value
        time.sleep(.035)
    raise RuntimeError("deadline waiting for "+fn.__name__)
def controls(cli):
    if sys.platform!="linux":raise ValueError("the out-of-tree hardlink counterfactual exercises Linux inotify")
    out={"binary_sha256":hashlib.file_digest(cli.open("rb"),"sha256").hexdigest(),"host":"linux","reconcile_secs":3600,
         "notification_deadline_secs":8,"debounce_ms":75}
    with tempfile.TemporaryDirectory() as test:
        t=Path(test);root=t/'project';root.mkdir();db=t/"graph";alias=t/"external.ts"
        api=root/"api.ts";api.write_text("export function oldSymbol(){return 1}\n")
        os.link(api,alias);log=t/"watch.stderr"
        base=[cli,"--db",db,"--repo","scope"]; env=dict(os.environ,SPANNERCG_NO_WATCH="0",SPANNERCG_FORCE_WATCH="0")
        def command(*args):return json.loads(subprocess.check_output([*base,*args],text=True,env=env,timeout=10))
        def names(s):return {n["name"] for n in command("query",s)["nodes"]}
        def revision():return command("status")["revision"]
        require(not db.exists(),"test archive exists")
        leftover=t/"disabled_archive"/"index"
        for cmd in [["watch",root],["daemon",root,"--token-file",t/"absent-token"]]:
            p=subprocess.run([cli,"--db",leftover,"--repo","scope",*cmd],capture_output=True,env={**env,"SPANNERCG_NO_WATCH":"1","SPANNERCG_FORCE_WATCH":"1"},timeout=5)
            require(p.returncode and b"SPANNERCG_NO_WATCH=1" in p.stderr and not leftover.parent.exists(),"disabled watch/daemon produced side effects or wrong error")
        out["explicit_disable_beats_force_before_archive_or_endpoint"]=True
        p=subprocess.run([cli,"--db",leftover,"archive-info"],capture_output=True,timeout=5);require(p.returncode and not leftover.parent.exists(),"read-only diagnostics initialized an archive");out["missing_archive_untouched"]=True
        with log.open("wb") as err:
            proc=subprocess.Popen([*base,"watch",root,"--debounce-ms","75","--reconcile-secs","3600"],stderr=err,stdout=subprocess.DEVNULL,env=env)
            try:
                until(lambda: "watch ready" in log.read_text())
                require("oldSymbol" in names("oldSymbol"),"original graph not published")
                old=revision()
                alias.write_text("export function viaAlias(){return 2}\n")
                require(api.read_text()==alias.read_text() and 'viaAlias' in api.read_text(),"source was not physically edited")
                # A directory watch on project/ is not notified about a write *via*
                # the alias in another directory. Check over multiple debounce periods.
                for _ in range(12):
                    require(revision()==old and "viaAlias" not in names("viaAlias"),"unexpected notification through outside alias")
                    require(command("writer-status")["writerActive"],"watcher was not alive")
                    time.sleep(.05)
                out["out_of_tree_write_visible_on_disk_but_not_in_index"]=True
                extra=root/"entry.ts";extra.write_text("import {viaAlias} from './api';\nexport function realCaller(){return viaAlias()}\n")
                (root/"decoy.ts").write_text("export function realCaller(){return 42}\n")
                until(lambda:"viaAlias" in names("viaAlias") and revision()!=old)
                require(command("writer-status")["writerActive"],"observed result after watcher exit")
                result=command("query","viaAlias");ids=[n["id"] for n in result["nodes"] if n["name"]=="viaAlias" and n["filePath"]=="api.ts"]
                require(len(ids)==1,"no unique target")
                def calls():
                    r=command("callers",ids[0]);require(r["root"]["id"]==ids[0] and not r["truncated"],"truncated or substituted caller query")
                    e={v["from"]["id"] for v in r["edges"] if v["kind"]=="calls" and v["to"]=={"id":ids[0],"repo":"scope"} and v["from"]["repo"]=="scope"}
                    return sorted((n["name"],n["filePath"]) for n in r["nodes"] if n["id"] in e)
                require(calls()==[("realCaller","entry.ts")],"same-name noncalling file selected as caller")
                out["directed_caller_paths"]=["entry.ts"];out["noncalling_decoy_excluded"]="decoy.ts"
                out["in_tree_notification_published_real_source"]=True
            finally:
                if proc.poll() is None:proc.send_signal(signal.SIGTERM)
                try:code=proc.wait(timeout=8)
                except subprocess.TimeoutExpired:proc.kill();proc.wait();raise
        require(code==0 and not command("writer-status")["writerActive"],"graceful exit did not release writer lease")
        before=revision();extra.write_text("export function afterStop(){return 1}\n")
        require(revision()==before and "afterStop" not in names("afterStop"),"graph changed without watcher")
        command("sync",root);require("afterStop" in names("afterStop"),"manual sync did not recover")
        out["graceful_stop_then_manual_sync"]=True
    return out
if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--cli",type=Path,required=True);p.add_argument("--out",type=Path,required=True);a=p.parse_args()
    v=controls(a.cli.resolve());a.out.write_text(json.dumps(v,indent=2)+"\n");print(json.dumps(v))
