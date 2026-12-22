"""Re-index each exact, individually reviewed project and variant; never use stored answers as actuals."""
import argparse,json,os,subprocess,tempfile
from pathlib import Path
from framework_matrix import read
from framework_integrations import measure
from semantic_policy import PIN,POLICY_SHA256,policy,assess,digest,need
HERE=Path(__file__).resolve().parent
def run(binary,up,*,plan_loader=policy,policy_sha256=POLICY_SHA256,observer=None):
    binary=binary.resolve();up=up.resolve()
    sha=digest(binary.read_bytes());need(subprocess.check_output(["git","-C",up,"rev-parse","HEAD"],text=True).strip()==PIN,"reference not pinned")
    subprocess.run(["git","-C",up,"diff","--quiet","HEAD","--"],check=True)
    literal={}
    for flag in ("--framework-integration","--native-and-app"):
        for t in json.loads(subprocess.check_output(["node",HERE/"original_fixtures.cjs",up,flag])):literal[t["suite"],t["test"]]=t["files"]
    rows=[]
    for p in plan_loader():
        base=literal[p["suite"],p["test"]]
        hashes=lambda fs:{k:digest(v.encode()) for k,v in sorted(fs.items())}
        need(hashes(base)==p["inputs"],p["id"]+": fixture changed")
        row={"id":p["id"],"suite":p["suite"],"test":p["test"],"source_sha256":hashes(base),"variants":[]};rows.append(row)
        for v in p["variants"]:
            with tempfile.TemporaryDirectory() as work:
                tmp=Path(work); fixture=tmp/"fixture";fixture.mkdir();home=tmp/"home";home.mkdir();db=tmp/"graph.sqlite"
                env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home),SPANNERCG_KERNEL="0",SPANNERCG_NO_DAEMON="1",SPANNERCG_NO_WATCH="1",SPANNERCG_WORKERS="1",LLVM_PROFILE_FILE=str(tmp/"%p.profraw"))
                files=dict(base)
                for file,old,new in v["edits"]:
                    if old is None:need(file not in files,"addition unexpectedly exists");files[file]=new
                    elif new is None:need(files.get(file)==old,"deleted preimage changed");del files[file]
                    else:need(files[file].count(old)==1,"edit preimage not unique");files[file]=files[file].replace(old,new)
                need(hashes(files)==v["inputs"],p["id"]+": control bytes changed")
                for f,body in files.items():
                    dest=fixture/f;dest.parent.mkdir(exist_ok=True,parents=True);dest.write_bytes(body.encode())
                def invoke(cmd):return subprocess.check_output(cmd,cwd=tmp,env=env,stderr=subprocess.PIPE,timeout=60)
                def call(*args):return json.loads(invoke([binary,"--db",db,"--repo","controlled",*args]))
                call("index",fixture);graph,labels_port,nodes=read(db,True)
                if v["name"]=="literal":
                    invoke(["node",up/"dist/bin/codegraph.js","index",fixture,"--quiet"])
                    g,labels,_=read(fixture/".spannercg/spannercg.db",False)
                    domains={"cross_file":{e for e in g if e[0][0]!=e[2][0]},"reference_synthesis":set().union(*labels.values()),"route_out":{e for e in g if e[0][1]=="route" and e[1]!="contains"}}
                    row["domains"]={d:{"reference":sorted(domains[d]),"missing":sorted(domains[d]-graph),"raw_facts":measure(domains[d],graph)} for d in p["reference_domains"]}
                if observer is not None:
                    observations=observer(v,files,db,graph,labels_port,nodes,call)
                    row["variants"].append({"name":v["name"],"inputs":hashes(files),**observations})
                    continue
                observations=[];replies={}
                for c in v["checks"]:
                    a,k,b=c["edge"];e=(tuple(a),k,tuple(b));target=tuple(b)
                    if target not in replies:
                        res=call("impact",b[2],"--file",b[0],"--depth","1");ep=lambda n:(n["filePath"],n["kind"],n["name"],n["startLine"],n["endLine"])
                        valid="root" in res and res.get("truncated") is False and ep(res["root"])==target
                        edges=set()
                        if valid:
                            ids={n["id"]:ep(n) for n in res["nodes"]+[res["root"]]}
                            for edge in res["edges"]:
                                src,dst=edge["from"],edge["to"]
                                need(src["repo"]==dst["repo"]=="controlled" and src["id"] in ids and dst["id"] in ids,"unpublished endpoint in impact")
                                edges.add((ids[src["id"]],edge["kind"],ids[dst["id"]]))
                        replies[target]=valid,edges
                    valid,edges=replies[target]
                    observations.append({"edge":c["edge"],"endpoints_present":e[0] in nodes and e[2] in nodes,"graph":e in graph,"public_root_exact":valid,"public":e in edges})
                row["variants"].append({"name":v["name"],"inputs":hashes(files),"checks":observations})
    need(digest(binary.read_bytes())==sha,"candidate changed mid-run")
    # JSON-normalize natural tuples before comparing against the signed-off contract.
    return json.loads(json.dumps({"reference":PIN,"binary_sha256":sha,"policy_sha256":policy_sha256,"cases":rows}))
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("upstream",type=Path);p.add_argument("binary",type=Path);p.add_argument("--out",type=Path,required=True);a=p.parse_args()
    receipt=run(a.binary,a.upstream);a.out.write_text(json.dumps(receipt,indent=2)+"\n")
    _,accepted,errors=assess(receipt,receipt["binary_sha256"])
    print("Individually supported:",len(accepted),"of",sum(len(c["omissions"])for c in policy()))
    for err in errors:print(err)
    return int(bool(errors))
if __name__=="__main__":raise SystemExit(main())
