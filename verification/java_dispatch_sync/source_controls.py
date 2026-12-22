#!/usr/bin/env python3
"""Independent source control: two javac-valid alternatives, one observed runtime dispatch."""
import argparse,hashlib,json,shutil,sqlite3,subprocess,tempfile
from pathlib import Path
def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def main():
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('--binary',type=Path,required=True);a.add_argument('--out',type=Path,required=True);args=a.parse_args()
    exe=args.binary.resolve();h=digest(exe)
    java=shutil.which("java")
    if not java: raise RuntimeError("real JDK required")
    compiler=[java,"-m","jdk.compiler/com.sun.tools.javac.Main"]
    with tempfile.TemporaryDirectory() as work:
        d=Path(work);repo=d/"src";repo.mkdir();classes=d/"classes";classes.mkdir();db=d/"native.sqlite"
        def cli(*xs):return json.loads(subprocess.check_output([exe,"--db",db,"--repo","r","--json",*xs]))
        src={"Reader.java":"public interface Reader {\n int read();\n}\n",
             "Local.java":"public final class Local implements Reader {\n public int read(){return 17;}\n}\n",
             "Remote.java":"public final class Remote implements Reader {\n public int read(){return 23;}\n}\n",
             "Main.java":"public final class Main {\n public static void main(String[] args) { Reader one = new Local(); System.out.println(one.read()); }\n}\n"}
        for k,v in src.items():(repo/k).write_text(v)
        compile_args=[*compiler,'-encoding','UTF-8','-proc:none','-d',classes,*sorted(repo.glob('*.java'))]
        subprocess.run(compile_args,check=True)
        runtime=subprocess.check_output([java,'-cp',classes,'Main'],text=True).strip()
        if runtime!="17":raise AssertionError(runtime)
        def verify(expected):
            con=sqlite3.connect(f"file:{db}?mode=ro",uri=True)
            iface=con.execute("SELECT id FROM node WHERE repo='r' AND path='Reader.java' AND kind='method' AND name='read'").fetchone()[0]
            paths=dict(con.execute("SELECT id,path FROM node WHERE repo='r'"))
            con.close()
            r=cli("callees",iface)
            if r["truncated"]:raise ValueError("unexpected truncation")
            got={paths[e["to"]["id"]] for e in r['edges'] if e['kind']=='calls' and e['from']['id']==iface and e.get('semantics')=='possible-virtual' and e['provenance']=='heuristic'}
            if got!=expected:raise AssertionError((expected,got,r))
            for e in r['edges']:
                if paths[e['to']['id']] not in got:continue
                for tool in ["callers","impact"]:
                    inc=cli(tool,e["to"]["id"],*(["--depth","1"] if tool=="impact" else []))
                    if not any(z["from"]["id"]==iface and z["to"]["id"]==e["to"]["id"] and z.get("semantics")=="possible-virtual" for z in inc["edges"]):raise AssertionError(inc)
            return sorted(got)
        index=cli("index",repo);initial=verify({"Local.java","Remote.java"})
        (repo/"Remote.java").write_text(src["Remote.java"].replace(" implements Reader",""))
        subprocess.run(compile_args,check=True)
        sync=cli("sync",repo);after=verify({"Local.java"})
        bad=src["Local.java"].replace("int read()","long read()")
        (repo/"Local.java").write_text(bad)
        failed=subprocess.run(compile_args,capture_output=True,text=True)
        if failed.returncode==0:raise ValueError("javac unexpectedly accepted mismatched return")
        cli("sync",repo);invalid=verify(set())
        out={"source_sha256":{k:hashlib.sha256(v.encode()).hexdigest() for k,v in src.items()},"binary_sha256":h,"script_sha256":digest(Path(__file__)),
             "javac":subprocess.check_output([*compiler,"-version"],text=True).strip(),"jvm_observed_value":runtime,
             "candidate_files_before":initial,"candidate_files_after_removed_implements":after,"bad_return_javac_rejected":True,"bad_return_candidates":invalid,"added":index["sourceChanges"]["added"],"modified":sync["sourceChanges"]["modified"],
             "meaning":"Static candidate set: both direct declarations. This run actually invoked Local only. No runtime execution proof for Remote."}
        if digest(exe)!=h:raise RuntimeError("subject binary changed")
        args.out.write_text(json.dumps(out,indent=2)+"\n")
        print(out["javac"],initial,runtime,after,invalid)
if __name__=="__main__":main()
