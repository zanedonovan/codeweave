"""Actual go/types+compile and Rust MIR before any graph implementation change."""
import hashlib,json,os,re,subprocess,sys,tempfile
from pathlib import Path
from fixtures import variants
H=Path(__file__).resolve().parent
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
def sha(p):
 with open(p,'rb')as f:return hashlib.file_digest(f,'sha256').hexdigest()
def sh(s):return hashlib.sha256(s.encode()).hexdigest()
def measure(go,rustc):
 cases=variants();rows=[]
 with tempfile.TemporaryDirectory(prefix='factory-chain29-')as d:
  w=Path(d);env={**os.environ,'GOPROXY':'off','GO111MODULE':'off','GOWORK':'off','GOTOOLCHAIN':'local','GOCACHE':str(w/'go-cache'),'GOMAXPROCS':'2','LLVM_PROFILE_FILE':os.devnull,'RUSTFLAGS':''}
  def run(*cmd):return subprocess.run(cmd,cwd=w,env=env,capture_output=True,text=True,timeout=180)
  probe=w/'types-probe';b=run(go,'build','-p=2','-o',probe,H/'types.go');assert b.returncode==0,b.stderr
  for i,(name,(data,valid,member,wanted))in enumerate(cases.items()):
   root=w/str(i);root.mkdir();paths=[]
   for path,s in data.items():f=root/path;f.write_text(s);paths.append(f)
   row={'case':name,'source_sha256':{p:sh(s)for p,s in data.items()},'compiler_accepted':valid,'expected_graph_member':wanted}
   if name.startswith('go-'):
    c=run(go,'tool','compile','-o',root/'p.o',*paths);s=run(probe,*paths);assert(c.returncode==0)==valid and (s.returncode==0)==valid,(name,c.stderr,c.stdout,s.stderr)
    row.update(compiler_rc=c.returncode,type_probe_rc=s.returncode)
    if valid:
     sel=json.loads(s.stdout);assert sel['Object']==member,(name,sel,member);row['selection']=sel
    else:row['diagnostics']=(c.stdout+c.stderr+s.stderr).replace(str(w),'<fixture-root>')[:1800]
   else:
    mir=root/'module.mir';c=run(rustc,'--edition=2021','--crate-name','controlled','--crate-type=lib','--emit=mir','-o',mir,*paths);assert(c.returncode==0)==valid,(name,c.stderr)
    row['compiler_rc']=c.returncode
    if valid:
     body=mir.read_text().split('fn caller()')[1].split('\n}\n')[0]
     lines=[x.strip()for x in body.splitlines()if re.search(r'::'+re.escape(member.split('::')[1])+r'\(',x)]
     assert len(lines)==1 and (member.split('::')[0] in lines[0] or '<W as Draw>' in lines[0]),(name,lines,member);row['mir_member_call']=lines[0]
    else:row['diagnostics']=c.stderr.replace(str(w),'<fixture-root>')[:1800]
   rows.append(row);print(name,'actual accepted'if valid else'actual compiler rejected',flush=True)
  ver=run(go,'version');rv=run(rustc,'-V');assert ver.returncode==rv.returncode==0
 return dict(upstream=PIN,driver_sha256=sha(__file__),fixture_sha256=sha(H/'fixtures.py'),go_probe_sha256=sha(H/'types.go'),go_executable_sha256=sha(go),rustc_executable_sha256=sha(rustc),go_version=ver.stdout.strip(),rustc_version=rv.stdout.strip(),cases=rows)
if __name__=='__main__':
 go,rustc,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(go,rustc);out.write_text(json.dumps(m,indent=2)+'\n')
