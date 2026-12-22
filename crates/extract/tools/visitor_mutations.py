#!/usr/bin/env python3
"""Seven reviewed semantic defects tested in a disposable, offline local clone.

A mutation counts as killed only if the unmodified corpus first passes and an
actual per-fixture differential subsequently fails (not cargo/compilation
errors, timeouts, missing anchors, or infrastructure problems).
"""
import argparse,json,os,subprocess,tempfile,time
from pathlib import Path
C = [
 ("erlang","erlang.rs",'if function == "cast"', 'if function == "call"'),
 ("arkts","tsjs/arkts.rs",'self.create_node("struct", &name, n, attrs)', 'self.create_node("class", &name, n, attrs)'),
 ("solidity","solidity.rs",'ctx.reference(row, "extends", target, n)', 'ctx.reference(row, "implements", target, n)'),
 ("objc","objc.rs",'ctx.reference(row, "extends", ctx.text(base), base)', 'ctx.reference(row, "implements", ctx.text(base), base)'),
 ("vbnet","vbnet.rs",'ctx.reference(ctx.top(), "instantiates", name, n);','ctx.reference(ctx.top(), "calls", name, n);'),
 ("pascal","pascal.rs",'ctx.reference(row, "function_ref", &name, n)','ctx.reference(row, "calls", &name, n)'),
 ("cobol","cobol.rs",'ctx.extend_end_line(r, group_ends[i]);','ctx.extend_end_line(r, end(n));'),
]
def main():
 a=argparse.ArgumentParser();a.add_argument("repository",type=Path);a.add_argument("output",type=Path);a.add_argument("--revision",default="HEAD");a.add_argument("--scratch",type=Path);a=a.parse_args()
 root=a.repository.resolve();rev=subprocess.check_output(["git","-C",root,"rev-parse",a.revision],text=True).strip();results=[]
 env=dict(os.environ,CARGO_BUILD_JOBS="1",CARGO_INCREMENTAL="0",CARGO_PROFILE_DEV_DEBUG="0",CARGO_NET_OFFLINE="true")
 with tempfile.TemporaryDirectory(prefix="codeweave-visitors-",dir=a.scratch) as ws:
  repo=Path(ws)/"checkout";subprocess.run(["git","clone","-q","--local","--no-hardlinks",root,repo],check=True);subprocess.run(["git","-C",repo,"checkout","-q","--detach",rev],check=True)
  env["CARGO_TARGET_DIR"]=str(Path(ws)/"target");cmd=["cargo","test","--locked","--offline","-p","cg-extract","--test","extraction","compare_pinned_specialized_source_modes","--","--exact"]
  def test():
   try: return subprocess.run(cmd,cwd=repo,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=900)
   except subprocess.TimeoutExpired:return None
  base=test()
  if base is None or base.returncode!=0 or "test result: ok. 1 passed" not in base.stdout:
   raise RuntimeError("baseline failed or did not run: "+(base.stdout[-1500:] if base else "timeout"))
  for name,file,old,new in C:
   p=repo/"crates/kernel/src"/file;s=p.read_text();start=time.monotonic();detail=""
   if s.count(old)!=1:status="anchor_not_unique"
   else:
    try:p.write_text(s.replace(old,new));result=test()
    finally:p.write_text(s)
    if result is None:status="timeout"
    elif result.returncode==0:status="survived"
    else:
     evidence=next((x for x in result.stdout.splitlines() if "first missing:" in x and "first extra:" in x),"")
     status="killed" if "compare_pinned_specialized_source_modes ... FAILED" in result.stdout and evidence else "run_error"
     detail=evidence.split(" expected,")[0] if evidence else result.stdout[-350:]
   results.append({"language":name,"file":file,"replace":old,"with":new,"result":status,"oracle_mismatch":detail})
   print(name,status,round(time.monotonic()-start,1),flush=True)
 a.output.write_text(json.dumps({"revision":rev,"baseline":"passed","suite":"pinned specialized source-local oracle","mutations":results},indent=2)+"\n")
 return int(any(r["result"]!="killed" for r in results))
if __name__=="__main__":raise SystemExit(main())
