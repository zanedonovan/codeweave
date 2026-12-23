"""Pinned library guard and in-memory Gin HTTP controls (no listening socket)."""
import hashlib,json,os,shutil,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
PINS={
 "github.com/gogf/gf/v2":("v2.7.0","h1:CjxhbMiE7oqf6K8ZtGuKt3dQEwK4vL6LhiI+dI7tJGU=","b04065457483f94aac97ce19c3b42d42cbf0d2c1"),
 "github.com/gin-gonic/gin":("v1.10.0","h1:nTuyha1TYqgedzytsKYqna+DfLos46nTv2ygFy86HFU=","75ccf94d605a05fe24817fc2f166f6f2959d5cea")
}
def sha(p):
 with open(p,"rb")as f:return hashlib.file_digest(f,"sha256").hexdigest()
def measure():
 env=dict(os.environ);env.update(GOPROXY="https://proxy.golang.org",GOSUMDB="sum.golang.org",GOTOOLCHAIN="local")
 # All module/tool writes must go to the explicitly selected job cache.
 env["GOPATH"]=env.get("GOPATH",str(Path(env["GOMODCACHE"]).parent/"go-local"))
 offline=dict(env,GOPROXY="off")
 def go(cwd,args,e=env):
  return subprocess.check_output(["go",*args],cwd=cwd,env=e,stderr=subprocess.STDOUT,text=True,timeout=240)
 with tempfile.TemporaryDirectory()as d:
  root=Path(d); pins={}
  for mod,(version,sum_,commit)in PINS.items():
   r=json.loads(go(root,["mod","download","-json",mod+"@"+version]))
   assert r["Sum"]==sum_ and r.get("Origin",{}).get("Hash")==commit,(mod,r)
   pins[mod]=dict(version=version,checksum=sum_,commit=commit,module_sha256=sha(r["GoMod"]),zip_sha256=sha(r["Zip"]))
   if mod.startswith("github.com/gogf/"):gf=Path(r["Dir"])
  # Copy authenticated production module, deliberately exclude original tests
  # (many exercise listening HTTP servers); only the inert probe is executed.
  copy=root/"gf";shutil.copytree(gf,copy,ignore=shutil.ignore_patterns("*_test.go"),copy_function=shutil.copy)
  for p in copy.rglob("*"):
   p.chmod(p.stat().st_mode | 0o200)
  copy.chmod(copy.stat().st_mode | 0o200)
  fixture=copy/"net/ghttp/codeweave_signature_test.go"; shutil.copyfile(H/"binder_test.go",fixture)
  fns={p:sha(gf/p)for p in ("net/ghttp/ghttp_server_service_handler.go","net/ghttp/ghttp_server_service_object.go","util/gmeta/gmeta.go","frame/g/g.go","go.mod","go.sum")}
  go(copy,["mod","download"])
  a=go(copy,["test","-p=2","-vet=off","-count=1","-run","^TestCodeweaveSignature$","-v","./net/ghttp"],offline)
  assert a.count("--- PASS: TestCodeweaveSignature/")==16,a
  gin=root/"gin";gin.mkdir(); (gin/"go.mod").write_text("module local.invalid/codeweave\ngo 1.21\nrequire github.com/gin-gonic/gin v1.10.0\n")
  shutil.copyfile(H/"gin_test.go",gin/"gin_test.go")
  go(gin,["mod","tidy"])
  b=go(gin,["test","-p=2","-vet=off","-count=1","-run","^TestCodeweaveGin$","-v","."],offline)
  assert "--- PASS: TestCodeweaveGin "in b and b.count("--- PASS: TestCodeweaveGin/")==3,b
  return dict(go=go(root,["version"],offline).strip(),pins=pins,source_sha256=fns,probe_sha256={f:sha(H/f)for f in ("binder_test.go","gin_test.go","sdk.py")},gin_lock_sha256=sha(gin/"go.sum"),goframe_output=a,gin_output=b,scope="Real GoFrame internal signature check and gmeta.Data, plus in-memory Gin ServeHTTP on inert own test fixture. Never starts server. No database or application project execution.")
if __name__=="__main__":
 r=measure();Path(sys.argv[1]).write_text(json.dumps(r,indent=2)+"\n");print(r["goframe_output"]);print(r["gin_output"])
