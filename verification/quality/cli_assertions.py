#!/usr/bin/env python3
"""Replay all original output/exit predicates in three pinned CLI suites with both CLIs."""
import argparse,hashlib,json,os,re,subprocess,tempfile
from pathlib import Path
from check_reference import PIN
UTIL="export function util(x: number){ return x + 1; }\n"
SOURCES=[
    {"src/util.ts":UTIL},
    {"a/state.ts":'export function setState(x: number): void {\n  console.log("A", x);\n}\n',
     "b/state.ts":'export function setState(y: string): void {\n  console.log("B", y);\n}\n'},
    {"src/auth.ts":"export function parseToken(t: string){ return t.trim(); }\nexport function parseTokenExpiry(t: string){ return Date.parse(t); }\n"},
    {"src/util.ts":UTIL,"src/helper.ts":"import { util } from './util';\nexport function helper(){ return util(1); }\n",
     "src/helper.test.ts":"import { helper } from './helper';\ntest('t', () => helper());\n"}]
CASES=[
 (0,"node-command",'file mode via -f reads the file (was rejected as "missing required argument")',["node","-f","src/util.ts"]),
 (0,"node-command","a path-like positional still routes to file mode",["node","src/util.ts"]),
 (0,"node-command","a bare symbol positional still routes to symbol mode",["node","util"]),
 (0,"node-command","neither symbol nor file gives a usage error, not commander's cryptic one",["node"]),
 (1,"node-command","`node <symbol> -f <file>` prints the pinned definition WITH its source body",["node","setState","-f","a/state.ts"]),
 (2,"query-command","human output ranks results without rendering a raw score as a percentage",["query","parseToken","-l","5"]),
 (2,"query-command","--json still carries the raw numeric score for programmatic use",["query","parseToken","-l","5","--json"]),
 (3,"affected-paths","bare-relative, ./-prefixed, and absolute paths all resolve the same affected test",["affected"])]
def sha(d):return hashlib.sha256(d).hexdigest()
def run(cmd,env):
    p=subprocess.run(cmd,capture_output=True,env=env,timeout=45,text=True);return (p.returncode,p.stdout,p.stderr)
def examine(idx,r):
    code,out,err=r[0];checks={"exit0":code==0} if idx!=3 else {"exit_nonzero":code!=0}
    if idx in (0,1):checks.update(file="src/util.ts" in out,source="export function util" in out)
    if idx==0:checks["line_number"]=bool(re.search(r"1\s+export function util",out))
    if idx==2:checks.update(symbol="util" in out,location="Location:" in out)
    if idx==3:checks.update(helps=bool(re.search(r"symbol name|file",err,re.I)),not_commander=not re.search("missing required argument",err))
    if idx==4:checks.update(file="a/state.ts" in out,line_number=bool(re.search(r"1\s+export function setState\(x: number\)",out)),first='console.log("A", x)' in out,not_second='console.log("B", y)' not in out)
    if idx==5:checks.update(symbol="parseToken" in out,no_score_pct=not re.search(r"\(\d+%\)",out),no_pct="%" not in out)
    if idx==6:
        try:data=json.loads(out)
        except ValueError:data=None
        ok=isinstance(data,list)
        checks.update(is_array=ok,nonempty=ok and len(data)>0,numeric_raw_score=bool(ok and data and isinstance(data[0],dict) and type(data[0].get("score")) in (float,int)))
    if idx==7:
        for i,k in enumerate(("bare","dot_relative","absolute")):
            c,v,_=r[i];checks[k]=c==0 and [s.strip() for s in v.splitlines() if s.strip()]==["src/helper.test.ts"]
    return {k:bool(v) for k,v in checks.items()}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("upstream",type=Path);p.add_argument("binary",type=Path);p.add_argument("--out",type=Path,required=True);p.add_argument("--port-profile",choices=("native","upstream-local"),default="native",help="Pass the same explicit -p checkout as the original; native stays unchanged.");a=p.parse_args()
    up=a.upstream.resolve();b=a.binary.resolve()
    if subprocess.check_output(["git","-C",up,"rev-parse","HEAD"],text=True).strip()!=PIN:raise ValueError("unexpected upstream")
    cases=[]
    with tempfile.TemporaryDirectory() as work:
        w=Path(work);h=w/"home";h.mkdir();env=dict(os.environ,HOME=str(h),XDG_CONFIG_HOME=str(h),SPANNERCG_KERNEL="0",SPANNERCG_NO_DAEMON="1",SPANNERCG_NO_WATCH="1",SPANNERCG_WORKERS="1")
        for group,fs in enumerate(SOURCES):
            roots={};cmds={}
            for name in ("reference","port"):
                d=w/(name+str(group));src=d/"source";src.mkdir(parents=True)
                for k,v in fs.items():
                    dest=src/k;dest.parent.mkdir(exist_ok=True,parents=True);dest.write_text(v)
                cmd=["node",up/"dist/bin/codegraph.js"] if name=="reference" else [b,"--db",d/"db.sqlite","--repo","fixture"]
                code,_,err=run([*cmd,"index",src],env)
                if code:raise ValueError((name,"index",err[-200:]))
                roots[name]=src;cmds[name]=cmd
            for i,(g,suite,title,args) in enumerate(CASES):
                if group!=g:continue
                row={"file":f"__tests__/cli-{suite}.test.ts","test":title,"inputs_sha256":{k:sha(v.encode()) for k,v in fs.items()}}
                row["original_source_sha256"]=sha((up/row["file"]).read_bytes())
                for name,cmd in cmds.items():
                    opts=["-p",roots[name]] if name=="reference" or a.port_profile=="upstream-local" else []
                    variants=[args] if i!=7 else [["affected",path,"--quiet"] for path in ("src/util.ts","./src/util.ts",roots[name]/"src/util.ts")]
                    checks=examine(i,[run([*cmd,*v,*opts],env) for v in variants])
                    row[name+"_passed"]=all(checks.values());row[name+"_predicates"]=checks
                cases.append(row)
    report={"port_profile":a.port_profile,"reference":PIN,"binary_sha256":sha(b.read_bytes()),"scope":"All eight static test cases, the original inputs and all asserted CLI output/exit predicates, manually transcribed against pinned file hashes. Run each engine's public index with defaults instead of the original TypeScript CodeGraph.initSync setup API. Select the index on Rust with --db/--repo. In upstream-local profile pass exactly the same explicit -p checkout option as upstream; in native profile preserve historical no -p. No output, path or score rewrites. A failure is an observed contract mismatch, not necessarily a desired CLI change.","cases":cases}
    a.out.write_text(json.dumps(report,indent=2)+"\n")
    print("original",sum(c["reference_passed"] for c in cases),"port",sum(c["port_passed"] for c in cases),"of",len(cases))
    if not all(c["reference_passed"] for c in cases):return 2
    return not all(c["port_passed"] for c in cases)
if __name__=="__main__":raise SystemExit(main())
