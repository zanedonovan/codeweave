"""Actual Go compiler on the reviewer-requested primitive shadow/named pointer guards."""
import json,os,subprocess,sys,tempfile
from pathlib import Path
from compiler import sha,sh
PROVIDER='package p\ntype Base struct{}\nfunc (*Base) Work(){}\n'
CALLER='package p\nfunc caller(){New().Work()}\n'
BASE={'provider.go':PROVIDER,'consumer.go':CALLER,'embedding.go':'package p\ntype Contract string\ntype W struct{ Contract; *Base }\n','factory.go':'package p\nfunc New() W{return W{Contract("x"),&Base{}}}\n'}
def measure(go):
 cases={'ordinary-builtin-embedding':(BASE,True),'same-package-builtin-competitor':({**BASE,'builtin.go':'package p\ntype string interface{ Work() }\n','factory.go':'package p\nfunc New() W{return W{nil,&Base{}}}\n'},False),'named-pointer-embedding':({**BASE,'embedding.go':'package p\ntype Contract *Base\ntype W struct{ Contract; *Base }\n','factory.go':'package p\nfunc New() W{return W{nil,&Base{}}}\n'},False)}
 rows=[]
 with tempfile.TemporaryDirectory(prefix='factory29-builtins-')as tmp:
  w=Path(tmp);env={**os.environ,'GOPROXY':'off','GO111MODULE':'off','GOWORK':'off','GOTOOLCHAIN':'local','GOCACHE':str(w/'cache'),'LLVM_PROFILE_FILE':os.devnull}
  for i,(name,(data,wanted))in enumerate(cases.items()):
   p=w/str(i);p.mkdir();files=[]
   for f,s in data.items():x=p/f;x.write_text(s);files.append(x)
   r=subprocess.run([go,'tool','compile','-o',p/'package.o',*files],cwd=w,env=env,capture_output=True,text=True,timeout=60);assert(r.returncode==0)==wanted,(name,r.stdout,r.stderr)
   rows.append(dict(case=name,source_sha256={f:sh(s)for f,s in data.items()},compiler_rc=r.returncode,diagnostics=(r.stdout+r.stderr).replace(str(w),'<fixture-root>')[:1800]))
 return dict(driver_sha256=sha(__file__),compiler_executable_sha256=sha(go),scope='Additional compiler guards; no new original credit.',cases=rows)
if __name__=='__main__':
 go,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(go);out.write_text(json.dumps(m,indent=2)+'\n');print(len(m['cases']),'actual Go compiler opacity controls')
