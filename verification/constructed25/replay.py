"""Re-run the same 32 historical invocations; qualify the fixed24 denominator, never add sites."""
import hashlib, importlib.util, json, sys
from pathlib import Path
H=Path(__file__).resolve().parent
S=importlib.util.spec_from_file_location('paired',H.parent/'local_es_calls/paired.py');P=importlib.util.module_from_spec(S);S.loader.exec_module(P)
def sha(f):
    with open(f,'rb')as a:return hashlib.file_digest(a,'sha256').hexdigest()
def measure(up,cli,prior):
    old=json.loads(prior.read_text());new=P.measure(up,cli)
    def key(r):return (r["file"],r["line"],r["title"],r.get("parameter_id"),json.dumps(r.get("parameter_origin"),sort_keys=True),r["expect_sites"])
    a={key(r):r for r in old["cases"]};b={key(r):r for r in new["cases"]}
    assert a.keys()==b.keys() and len(a)==32 and new["source_sha256"]==old["source_sha256"]
    assert all(r["reference"]["status"]=="passed" for r in b.values())
    selected=[k for k in a if k[1] in (1970,1989,2074,2115)];assert len(selected)==24 and sum(k[-1] for k in selected)==78
    assert sum(a[k]["rust"]["status"]=="passed"for k in selected)==12
    gains=[k for k in a if a[k]["rust"]["status"]!="passed" and b[k]["rust"]["status"]=="passed"]
    losses=[k for k in a if a[k]["rust"]["status"]=="passed" and b[k]["rust"]["status"]!="passed"]
    assert not losses and {(k[1],k[3])for k in gains}=={(1970,"Kotlin (val x = T())"),(1970,"Lua (x = T.new(); x:log())"),(2115,"Lua")},(gains,losses)
    new["new_declaration_sites"]=0
    new["prior_receipt_sha256"]=sha(prior);new["driver_sha256"]=sha(__file__)
    new["comparison"]={"fixed24":{"static_sites":4,"static_expect_sites":18,"expanded_expect_sites":78,"prior":12,"candidate":sum(b[k]["rust"]["status"]=="passed"for k in selected)},"broader32":{"prior":sum(r["rust"]["status"]=="passed"for r in a.values()),"candidate":sum(r["rust"]["status"]=="passed"for r in b.values())},"gains":[list(k) for k in gains],"losses":[list(k) for k in losses]}
    return new
if __name__=="__main__":
    up,cli,prior,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(up,cli,prior);out.write_text(json.dumps(m,indent=2)+"\n");print(m["comparison"])
