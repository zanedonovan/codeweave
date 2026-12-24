"""Actual local CLI/SDK declaration dependencies on compiler-qualified source bytes."""
import json,os,sqlite3,subprocess,sys,tempfile
from pathlib import Path
from fixtures import variants,BASE,COMMON,ALIAS as ACTUAL,PROVIDER,CALLER as CONSUMER,IMPL,LOCAL
from compiler import sha,hashes,PIN
H=Path(__file__).resolve().parent
def measure(up,old,cli,probe,compiler,preflight=False):
 receipt=json.loads(compiler.read_text())
 assert receipt["driver_sha256"]==sha(H/"compiler.py") and receipt["fixture_sha256"]==sha(H/"fixtures.py")
 recorded={r["case"]:r for r in receipt["cases"]}
 cases=variants()
 source=subprocess.check_output(["git","-C",up,"show",PIN+":__tests__/extraction.test.ts"])
 originals=json.loads(subprocess.check_output(["node",H.parent/"providers26/fixtures.cjs",up],input=source))
 cases["original-5272"]=(originals["5272"],False,None)
 rows=[]
 with tempfile.TemporaryDirectory()as d:
  w=Path(d);root=w/"project";root.mkdir();db=w/"archive.db"
  written=set()
  def put(data):
   for p in written-set(data):(root/p).unlink()
   written.clear();written.update(data)
   for p,s in data.items():f=root/p;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(s)
  def run(exe,*args,input=None,expect=True):
   env={**os.environ,"NO_COLOR":"1","GIT_CONFIG_NOSYSTEM":"1"}
   if exe==old or preflight:env["LLVM_PROFILE_FILE"]=os.devnull
   p=subprocess.run([exe,*args],input=input,text=True,cwd=w,capture_output=True,env=env,timeout=60)
   assert(p.returncode==0)==expect,(args,p.stderr)
   return p.stdout if expect else p.stderr
  def query(exe,db,*args,ok=True):
   r=run(exe,"--db",db,"--repo","r","--json",*args,expect=ok)
   return json.loads(r)if ok else r
  def archive(db):
   c=sqlite3.connect(db.resolve().as_uri()+"?mode=ro",uri=True)
   try:
    files=[json.loads(data)for data, in c.execute("SELECT data FROM file WHERE repo='r' ORDER BY path")]
    nodes={n["id"]:n for f in files for n in f["nodes"]}
    edges=[e for f in files for e in f["edges"]]
    return nodes,edges
   finally:c.close()
  def relation(db,wanted=True):
   n,e=archive(db);out=[]
   for r in e:
    if (r.get("metadata")or{}).get("basis")!="kotlin-local-actual-typealias":continue
    assert r["kind"]=="references" and r["provenance"]=="heuristic"
    assert r["metadata"]["runtimeVerified"] is False and r["metadata"]["classpathVerified"] is False
    a,b=n[r["source"]],n[r["target"]]
    out.append((a["filePath"],a["qualifiedName"],b["filePath"],b["qualifiedName"],r["metadata"]["relation"],r["line"],r["column"]))
   return sorted(out)
  def ids(db,file,qn,kind):
   n,_=archive(db)
   v=[k for k,x in n.items()if x["filePath"]==file and x["qualifiedName"]==qn and x["kind"]==kind]
   assert len(v)==1,(file,qn,v);return v[0]
  def navigation(db,target_file,qn):
   node=ids(db,target_file,qn,"class")
   alias=ids(db,ACTUAL,"demo::Lock","type_alias");expect=ids(db,COMMON,"demo::Lock","class")
   g=query(cli,db,"impact",node,"--depth","3")
   b=json.loads(run(probe,"bfs",db,"r",input=json.dumps({"id":node,"options":{"direction":"incoming","maxDepth":3,"edgeKinds":["references","imports"]}})))
   assert g["revision"]==b["revision"]
   for nodes in (g["nodes"],b["result"]["nodes"]):
    assert {alias,expect}.issubset({n["id"]for n in nodes}) and any(n["filePath"]==CONSUMER for n in nodes),nodes
   return sorted({n["filePath"] for n in b["result"]["nodes"]})
  def snapshot(db):
   c=sqlite3.connect(db.resolve().as_uri()+"?mode=ro",uri=True)
   try:return [[*c.execute(q)]for q in (
    "SELECT id,revision FROM repo ORDER BY id",
    "SELECT id,repo,qname,path,data FROM node ORDER BY 1,2,3,4",
    "SELECT repo,src,dst,kind,line,col,provenance FROM edge ORDER BY 1,2,3,4,5,6,7")]
   finally:c.close()
  put(BASE);query(old,db,"index",root);assert not relation(db)
  rep=query(cli,db,"sync",root);assert rep["published"]or preflight
  if not rep["published"]:db=w/"preflight.db";query(cli,db,"index",root)
  assert not query(cli,db,"sync",root)["published"]
  for name,(data,valid,target)in cases.items():
   assert hashes(data)==recorded[name]["source_sha256"]
   put(data);query(cli,db,"sync",root);edges=relation(db)
   wanted=valid and name!="import-competitor"
   row=dict(case=name,compiler_accepted=valid,edges=edges)
   if wanted:
    provider=IMPL if target=="demo.impl.LocalLock"else PROVIDER;qn=target.rsplit(".",1)[0]+"::LocalLock"
    alias_line=5 if name=="imported"else 3
    assert edges==sorted([
     (COMMON,"demo::Lock",ACTUAL,"demo::Lock","expect-to-alias",3,0),
     (ACTUAL,"demo::Lock",provider,qn,"alias-to-provider",alias_line,24)]),(name,edges)
    row["dependent_files"]=navigation(db,provider,qn)
   else:assert not edges,(name,edges)
   rows.append(row)
  put(BASE)
  for path,extra in [("src/jvmMain/java/demo/LocalLock.java","package demo; public class LocalLock { public void acquire() {} }"),("src/commonMain/kotlin/demo/Counterfeit.kt",LOCAL)]:
   put({**BASE,path:extra});query(cli,db,"sync",root);assert not relation(db)
   rows.append(dict(case="scoped-competitor-"+Path(path).suffix,declared_source_sha256=hashes({path:extra}),edges=[]))
  put(BASE);query(cli,db,"sync",root);fresh=w/"fresh.db";query(cli,fresh,"index",root);assert snapshot(db)==snapshot(fresh)
  for i,path in enumerate((COMMON,ACTUAL,PROVIDER)):
   proof=w/f"authority{i}.scip";enc=path.encode();proof.write_bytes(bytes([0x12,2+len(enc),0x0a,len(enc)])+enc)
   covered_db=w/f"authority{i}.db";query(cli,covered_db,"index",root)
   query(cli,covered_db,"sync",root,"--scip",proof);assert not relation(covered_db)
   checkpoint=snapshot(covered_db)
   assert "SCIP" in query(cli,covered_db,"sync",root,ok=False)
   assert snapshot(covered_db)==checkpoint
 return dict(upstream=PIN,source_sha256=receipt["source_sha256"],driver_sha256=sha(__file__),compiler_receipt_sha256=sha(compiler),fixture_sha256=sha(H/"fixtures.py"),previous_sha256=sha(old),candidate_sha256=sha(cli),sdk_sha256=sha(probe),preflight=preflight,scip_authority_synthetic=True,warm_fresh_equal=True,cases=rows)
if __name__=="__main__":
 up,old,cli,probe,compiler,out=map(lambda p:Path(p).resolve(),sys.argv[1:])
 r=measure(up,old,cli,probe,compiler,os.environ.get("CW28_PREFLIGHT")=="1")
 out.write_text(json.dumps(r,indent=2)+"\n");print(len(r["cases"]),"public declaration controls passed")
