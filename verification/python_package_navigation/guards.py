#!/usr/bin/env python3
"""Actual ordinary Python package-qualified symbol navigation comparison."""
from pathlib import Path
import tempfile,subprocess,sys,json,os,select,hashlib,ast,re
CW=Path(sys.argv[1]).resolve(strict=True)
UP=Path(sys.argv[2]).resolve(strict=True)
OUT=Path(sys.argv[3])
EXPECTED=sys.argv[4] if len(sys.argv)>4 else "f253017bc6f84675f107914030f6632abab6a873b7fe3447f6147e696db6c8ed"
# Reconstructed exact additional fixture; old raw guard/collision outputs
# were lost in the executor reset. New output is actual, not a reconstruction.
MODE=sys.argv[5] if len(sys.argv)>5 else "guard"
FIX={
 "pkg/__init__.py":"# ordinary package\n",
 "pkg/handlers.py":"def persist(value: int) -> int:\n    return value + 1  # PKG_BODY\n\ndef outer():\n    def nested():\n        return 3  # NESTED_FN\n    return nested()\n\nclass Session:\n    def request(self):\n        return 4  # CLASS_METHOD\n",
 "other/__init__.py":"# another ordinary package\n",
 "other/handlers.py":"def persist(value: int) -> int:\n    return value + 2  # OTHER_BODY\n",
 "app/__init__.py":"# explicit nested root package\n",
 "app/pkg/__init__.py":"# nested package\n",
 "app/pkg/handlers.py":"def persist(value: int) -> int:\n    return value + 3  # APP_BODY\n",
 "namespace/handlers.py":"def persist(value: int) -> int:\n    return value + 4  # NAMESPACE_BODY\n",
 "src/packaged/__init__.py":"# src-layout package\n",
 "src/packaged/handlers.py":"def persist(value: int) -> int:\n    return value + 5  # SRC_BODY\n",
}
QUERIES=[
 ("root-package","spannercg_node",{"symbol":"pkg.handlers.persist","includeCode":True}),
 ("app-root","spannercg_node",{"symbol":"app.pkg.handlers.persist","includeCode":True}),
 ("wrong-order","spannercg_node",{"symbol":"handlers.pkg.persist","includeCode":True}),
 ("namespace","spannercg_node",{"symbol":"namespace.handlers.persist","includeCode":True}),
 ("src-layout-alias","spannercg_node",{"symbol":"packaged.handlers.persist","includeCode":True}),
 ("literal-src-unmarked","spannercg_node",{"symbol":"src.packaged.handlers.persist","includeCode":True}),
 ("nested-function","spannercg_node",{"symbol":"pkg.handlers.nested","includeCode":True}),
 ("class-method-through-module","spannercg_node",{"symbol":"pkg.handlers.request","includeCode":True}),
 ("existing-class-method","spannercg_node",{"symbol":"Session.request","includeCode":True}),
 ("existing-nested-function","spannercg_node",{"symbol":"outer.nested","includeCode":True}),
 ("mismatched-file","spannercg_node",{"symbol":"pkg.handlers.persist","file":"other/handlers.py","includeCode":True}),
 ("correct-file-line","spannercg_node",{"symbol":"pkg.handlers.persist","file":"pkg/handlers.py","line":2,"includeCode":True}),
 ("wrong-file-line","spannercg_node",{"symbol":"pkg.handlers.persist","file":"pkg/handlers.py","line":6,"includeCode":True}),
 ("missing-qualifier","spannercg_node",{"symbol":"missing.handlers.persist","includeCode":True}),
]
if MODE=="collision":
    FIX["collision.py"]="class pkg:\n    class handlers:\n        def persist(self):\n            return 9  # EXACT_QNAME\n"
    QUERIES=[
     ("exact-precedence","spannercg_node",{"symbol":"pkg.handlers.persist","includeCode":True}),
     ("exact-method-pinned","spannercg_node",{"symbol":"pkg.handlers.persist","file":"collision.py","includeCode":True}),
     ("module-file-pinned","spannercg_node",{"symbol":"pkg.handlers.persist","file":"pkg/handlers.py","includeCode":True}),
     ("bare-symbol","spannercg_node",{"symbol":"persist","includeCode":True}),
    ]
elif MODE!="guard":raise SystemExit("use guard or collision")
def sha(p):
 with open(p,"rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def decode(r):
 if r.get("error"):return {"rpcError":r["error"]}
 result=r.get("result",{})
 if result.get("isError"):return {"toolError":result}
 t=result["content"][0]["text"]
 try:return json.loads(t)
 except json.JSONDecodeError:return t
def rpc(cmd,calls,cwd,env):
 p=subprocess.Popen(cmd,cwd=cwd,env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,bufsize=0)
 def req(method,i=None,**params):
  body={"jsonrpc":"2.0","method":method,"params":params}
  if i is not None:body["id"]=i
  p.stdin.write((json.dumps(body)+"\n").encode())
  if i is None:return
  while select.select([p.stdout],[],[],40)[0]:
   line=p.stdout.readline()
   if not line:raise RuntimeError("closed")
   r=json.loads(line)
   if r.get("id")==i:return r
  raise TimeoutError(method)
 try:
  assert req("initialize",1,protocolVersion="2025-11-25",capabilities={},clientInfo={"name":"python-qualifier","version":"1"}).get("result")
  req("notifications/initialized")
  return {label:decode(req("tools/call",i,name=name,arguments=args)) for i,(label,name,args) in enumerate(calls,2)}
 finally:
  p.stdin.close();p.wait(timeout=10)
  assert p.returncode==0,p.stderr.read().decode()
assert sha(CW)==EXPECTED
with tempfile.TemporaryDirectory(prefix="cw-python-qualifier-") as tmp:
 root=Path(tmp).resolve()
 for lane in ["native","original"]:
  for path,body in FIX.items():
   ast.parse(body,filename=path)
   f=root/lane/path;f.parent.mkdir(parents=True,exist_ok=True);f.write_text(body)
 home=root/"home";home.mkdir()
 env=dict({k:v for k,v in os.environ.items() if not k.startswith("SPANNERCG_")},
 HOME=str(home),XDG_CONFIG_HOME=str(home),SPANNERCG_NO_DAEMON="1",SPANNERCG_NO_WATCH="1",
 SPANNERCG_KERNEL="0",SPANNERCG_WORKERS="2")
 n=root/"native";u=root/"original"
 base=[str(CW),"--db",str(root/"graph.db"),"--repo","proof"]
 def run(cmd,cwd):
  p=subprocess.run(cmd,cwd=cwd,env=env,capture_output=True,text=True,timeout=40)
  assert p.returncode==0,(cmd,p.returncode,p.stderr)
  try:return json.loads(p.stdout)
  except json.JSONDecodeError:return p.stdout
 run(base+["index",str(n),"--store-source","--json"],n)
 run(["node",str(UP),"index","--store-source",str(u)],u)
 native=rpc(base+["serve","--mcp","--tools","all"],QUERIES,n,env)
 original=rpc(["node",str(UP),"serve","--mcp","--no-watch","--path",str(u)],QUERIES,u,env)
 # Real CLI parity for every node query, including file/line hint.
 cli={}
 for name,tool,args in QUERIES:
  argv=base+["node",args["symbol"],"--include-code","--json"]
  if "file" in args:argv.extend(["-f",args["file"]])
  if "line" in args:argv.extend(["--line",str(args["line"])])
  cli[name]=run(argv,n)
 for label,v in cli.items():assert v==native[label],(label,v)
 files=run(base+["files","--format","flat","--no-metadata","--json"],n)
 assert sha(CW)==EXPECTED
 rows={"nativeSha256":EXPECTED,"upstreamSha256":sha(UP),"fixture":FIX,"native":native,"original":original,"nativeCLI":cli,"inventory":files,"mode":MODE}
 OUT.write_text(json.dumps(rows,indent=2))
 for k in native:
  print("\n",k)
  print("original:",str(original[k])[:800])
  v=native[k]
  print("native:",[(n.get("name"),n.get("filePath"),n.get("qualifiedName")) for n in v.get("nodes",[])],v.get("reason"),v.get("root"))
 print("receipt",OUT,sha(OUT))
