#!/usr/bin/env python3
"""Compare the four original Spring/resource/mapper fixtures (not runtime Java applications)."""
import argparse,hashlib,json,os,subprocess,sys,tempfile
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"quality"))
from framework_matrix import PIN,read
SUITES={"connects controller ->":"typed-injection","bridges a Java mapper":"mapper","binds @Value":"property-keys","binds a config key only":"key-vs-method"}
TRUTH={"typed-injection":(9,8),"mapper":(2,2),"property-keys":(4,3),"key-vs-method":(1,1)}
def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream",type=Path);parser.add_argument("binary",type=Path);parser.add_argument("out",type=Path);parser.add_argument("--baseline-binary",type=Path)
    opt=parser.parse_args();up,b=opt.upstream.resolve(),opt.binary.resolve()
    assert subprocess.check_output(["git","-C",up,"rev-parse","HEAD"],text=True).strip()==PIN
    src=Path(__file__).resolve().parents[1]/"quality/original_fixtures.cjs"
    inputs=json.loads(subprocess.check_output(["node",src,up,"--framework-integration"]))
    cases=[]
    def cross(db,rust):
        return {e for e in read(db,rust)[0] if e[0][0]!=e[2][0]}
    for row in inputs:
        tag=next((v for k,v in SUITES.items() if row["test"].startswith(k)),None)
        if not tag:continue
        with tempfile.TemporaryDirectory() as work:
            w=Path(work);d=w/"project";d.mkdir();home=w/"home";home.mkdir()
            env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home),SPANNERCG_KERNEL="0",SPANNERCG_NO_DAEMON="1",SPANNERCG_WORKERS="1")
            for name,text in row["files"].items():f=d/name;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(text)
            def port(binary,label):
                db=w/(label+".sqlite")
                subprocess.run([binary,"--db",db,"--repo","case","index",d],check=True,capture_output=True,env=env,timeout=60)
                return cross(db,True)
            actual=port(b,"candidate")
            base=port(opt.baseline_binary.resolve(),"baseline") if opt.baseline_binary else None
            subprocess.run(["node",up/"dist/bin/codegraph.js","index",d,"--quiet"],check=True,capture_output=True,env=env,timeout=60)
            orig=cross(d/".spannercg/spannercg.db",False)
            row={"case":tag,"test":row["test"],"source_sha256":{k:hashlib.sha256(v.encode()).hexdigest() for k,v in row["files"].items()},
                 "original":len(orig),"exact":len(orig & actual),"missing":sorted(orig-actual),"port_only":sorted(actual-orig)}
            if base is not None:row["baseline_exact"]=len(orig&base)
            cases.append(row);assert (len(orig),len(orig&actual))==TRUTH[tag],row
            if tag=="typed-injection":
                assert len(orig-actual)==1 and next(iter(orig-actual))[1]=="calls" and any(edge[1]=="overrides" for edge in actual-orig)
            if tag=="property-keys":assert next(iter(orig-actual))[0][2]=="app.retryCount"
    assert len(cases)==len(SUITES)
    h=lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
    result={"scope":"Four pinned source-only workloads through both CLIs, distinct natural source and destination path, kind, name, start/end line and relation. Not method-count, ranking, holder-of-a-live-bean or executed SQL.","pinnedOriginal":PIN,"binary_sha256":h(b),"cases":cases}
    if opt.baseline_binary:result["baseline_binary_sha256"]=h(opt.baseline_binary)
    opt.out.write_text(json.dumps(result,indent=2)+"\n")
    for row in cases:print(row["case"],f'{row["exact"]}/{row["original"]}',"extras",len(row["port_only"]))
if __name__=="__main__":main()
