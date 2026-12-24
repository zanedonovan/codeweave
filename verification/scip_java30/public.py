"""Public Java SCIP exact declaration and ordinary invocation evidence.

Real producer baseline, separately shifted range, exact old/candidate CLI,
same-input derivation upgrade, warm/fresh/no-op and stale authority.
"""
import argparse
import hashlib
import json
import os
import shutil
import sqlite3
import subprocess
import tempfile
from pathlib import Path

H=Path(__file__).resolve().parent
PREFIX="scip-java maven . . ledger/"
OLD="17152420f5740820dbda04a5d4f0cfa132fb8e79369279474f15b90084158a0a"
OWNERS=["fromWallet","fromPeer","fromLabel","fromNew","fromNested","fromInterface","held","fields","value","argument","status","cast","unicode"]
def sha(p):
    with open(p,"rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def measure(old,new,artifacts,stage=False,baseline=False):
    old,new,artifacts=map(lambda p:Path(p).resolve(),(old,new,artifacts))
    assert sha(old)==OLD
    before,after=sha(old),sha(new)
    witness=json.loads((artifacts/"compiler.json").read_bytes())
    assert witness["producer_sha256"]==sha(H/"produce.py") and witness["decoder_source_sha256"]==sha(H/"Artifacts.java")
    assert witness["source_commit"]=="a609ba1adaf630292df5a73ec4ba06c170caba93"
    assert witness["maven_plugin_never_executed"] and witness["maven_pgp_not_independently_authenticated"]
    assert len(witness["actual_compiler_cases"])==2 and all(r["rc"]==0 for r in witness["compiler_runs"])
    assert witness["tampered"]=={"path":"ledger/Wallet.java","symbol":PREFIX+"Wallet#pay().","definition_span":[5,25,28],"altered_span":[5,66,69],"encoding":0,"all_other_decoded_fields_preserved":True}
    for name,digest in witness["fixture_sha256"].items():assert sha(H/"fixture"/name)==digest
    for name,digest in witness["artifacts_sha256"].items():assert sha(artifacts/name)==digest
    checks=[];observed={}
    def test(name,cond):
        assert cond,name
        checks.append(name)
    # Exact expected real producer declaration ranges from the observed
    # aggregate and existing raw graph anchors. The new explicit constructor
    # is the observed actual <init> Method at the real constructor name.
    want={}
    def add(file,name,kind,line,symbol):want[(f"ledger/{file}.java",name,kind,line)]=PREFIX+symbol
    add("Cart","Cart","class",3,"Cart#")
    for line,name in enumerate(OWNERS[:-1],4):add("Cart",name,"method",line,"Cart#"+name+"().")
    add("Payer","Payer","interface",2,"Payer#");add("Payer","pay","method",3,"Payer#pay().")
    add("Peer","Peer","class",2,"Peer#");add("Peer","pay","method",3,"Peer#pay().")
    add("Status","Status","enum",2,"Status#");add("Status","OK","enum_member",2,"Status#OK.");add("Status","WAIT","enum_member",2,"Status#WAIT.")
    for name,kind,line,symbol in [
        ("Wallet","class",2,"Wallet#"),("RATE","constant",3,"Wallet#RATE."),("FEE","constant",3,"Wallet#FEE."),
        ("balance","field",4,"Wallet#balance."),("pay","method",6,"Wallet#pay()."),
        ("pay","method",7,"Wallet#pay(+1)."),("Nested","class",8,"Wallet#Nested#"),("pay","method",8,"Wallet#Nested#pay().")
    ]:add("Wallet",name,kind,line,symbol)
    assert len(want)==28
    new_ids=dict(want);new_ids[("ledger/Wallet.java","Wallet","method",5)]=PREFIX+"Wallet#`<init>`()."
    negative={k:v for k,v in new_ids.items() if v!=PREFIX+"Wallet#pay()."};assert len(negative)==28
    moved={(p,n,k,line+(p=="ledger/Wallet.java")):v for (p,n,k,line),v in new_ids.items()}
    call_expect={
        "fromWallet":{("Wallet#pay().",4,47)},"fromPeer":{("Peer#pay().",5,43)},
        "fromLabel":{("Wallet#pay(+1).",6,46)},"fromNew":{("Wallet#pay().",7,47)},
        "fromNested":{("Wallet#Nested#pay().",8,54)},"fromInterface":{("Payer#pay().",9,49)},
        "held":set(),"fields":set(),"value":set(),"argument":{("Cart#value().",13,43)},
        "status":set(),"cast":set(),"unicode":set(),
    }
    with tempfile.TemporaryDirectory(prefix="cw-java30-public-") as dirname:
        d=Path(dirname);root=d/"project";shutil.copytree(H/"fixture",root)
        def cmd(exe,db,*args,ok=True):
            env={**os.environ}
            if exe==old:env["LLVM_PROFILE_FILE"]=os.devnull
            p=subprocess.run([exe,"--repo","r","--db",db,*args],env=env,capture_output=True,timeout=60)
            if ok:
                assert p.returncode==0,p.stderr.decode(errors="replace")[-1500:]
                return json.loads(p.stdout)
            assert p.returncode!=0
            return p.stderr.decode(errors="replace")
        def graph(db):
            fields={"repo":"id,revision","node":"id,path,name,kind,start_line,end_line,scip,data",
                    "ref":"src,kind,line,col,scip","edge":"src,dst,kind,line,col,provenance"}
            with sqlite3.connect(f"file:{db}?mode=ro",uri=True)as c:
                q={t:c.execute(f"select {s} from {t} order by {s}").fetchall()for t,s in fields.items()}
            assert len({r[0]for r in q["node"]})==len(q["node"])
            return q
        def ids(db):
            return {(p,n,k,l):scip for _,p,n,k,l,_,scip,_ in graph(db)["node"] if scip is not None}
        def ref_rows(db):
            q=graph(db);by={r[0]:(r[1],r[2],r[3],r[4]) for r in q["node"]}
            return {(by[src],kind,l,c,sym) for src,kind,l,c,sym in q["ref"] if sym is not None}
        def one(db,name):
            rows=[r for r in graph(db)["node"] if r[1]=="ledger/Cart.java" and r[2]==name and r[3]=="method"]
            assert len(rows)==1
            return rows[0]
        def sets(exe,db):
            out={}
            for name in OWNERS:
                x=cmd(exe,db,"callees",name)
                assert x["root"]["id"]==one(db,name)[0]
                by={n["id"]:n for n in x["nodes"]}
                out[name]={(by[e["to"]["id"]]["filePath"],by[e["to"]["id"]]["name"],by[e["to"]["id"]]["kind"],
                            by[e["to"]["id"]]["startLine"],e["kind"],e["line"],e["column"])
                           for e in x["edges"] if e["from"]["id"]==x["root"]["id"] and e["provenance"]=="scip"}
            return out
        def show(v):return {k:sorted(x) for k,x in v.items()}
        def selected_rows(db):
            return {name:{(kind,l,c,sym) for (p,n,k,_),kind,l,c,sym in ref_rows(db) if p=="ledger/Cart.java" and n==name and k=="method"} for name in OWNERS}
        def expected_targets(rows,identity):
            by={symbol:key for key,symbol in identity.items()}
            assert len(by)==len(identity)
            return {name:{(*by[sym],kind,l,c) for kind,l,c,sym in rr if sym in by}
                    for name,rr in rows.items()}
        def put(exe,db,op,artifact):return cmd(exe,db,op,root,"--scip",artifacts/artifact)
        warm=d/"warm.db";put(old,warm,"index","compiler.scip")
        test("previous actual genuine pin census",ids(warm)==want)
        test("previous explicit constructor not pinned",len(ids(warm))==28)
        rows=selected_rows(warm)
        test("actual old direct ordinary invocation source sites",{
            n:{(sym.removeprefix(PREFIX),l,c) for kind,l,c,sym in rr if kind=="calls" and sym.startswith(PREFIX)}
            for n,rr in rows.items()}==call_expect)
        test("actual method value not call",("references",10,55,PREFIX+"Wallet#pay().") in rows["held"])
        test("actual constructor mention not call",("references",7,38,PREFIX+"Wallet#`<init>`().") in rows["fromNew"])
        test("actual field term references",all(any(kind=="references" and sym==PREFIX+"Wallet#"+v+"." for kind,l,c,sym in rows["fields"]) for v in ("RATE","FEE","balance")))
        test("actual unspecified Unicode line abstains",rows["unicode"]==set())
        z=sets(old,warm);test("previous genuine qualified public edges",z==expected_targets(rows,want))
        observed["old_genuine"]=show(z)
        put(old,warm,"sync","altered.scip")
        test("previous actual shifted recursive definition incorrectly retained",ids(warm)==want and selected_rows(warm)==rows)
        z=sets(old,warm);test("previous actual shifted public edges falsely retained",z==expected_targets(rows,want))
        observed["old_altered"]=show(z)
        if baseline:
            test("previous binary unchanged",sha(old)==before)
            return {"previous_cli_sha256":before,"artifact_receipt_sha256":sha(artifacts/"compiler.json"),
                    "source_cases":observed,"checks":checks,"script_sha256":sha(__file__),
                    "scope":"Actual prior compiler and public source behavior. Altered artifact separate; no candidate credit."}
        if stage:
            warm=d/"stage.db";put(new,warm,"index","altered.scip")
        else:
            pinned=sqlite3.connect(f"file:{warm}?mode=ro",uri=True)
            pinned.execute("BEGIN")
            original=pinned.execute("select scip from node where path='ledger/Wallet.java' and name='pay' and start_line=6").fetchone()
            rev=pinned.execute("select revision from repo").fetchone()
            test("actual old reader starts with wrong pin",original==(PREFIX+"Wallet#pay().",))
            test("same-input epoch migration publishes",put(new,warm,"sync","altered.scip")["published"])
            test("pinned old reader unchanged",pinned.execute("select revision from repo").fetchone()==rev and pinned.execute("select scip from node where path='ledger/Wallet.java' and name='pay' and start_line=6").fetchone()==original)
            pinned.close()
        test("current altered removes only wrong Pay pin and binds exact explicit constructor",ids(warm)==negative)
        test("actual current raw source reference roles unchanged on controlled fixture",selected_rows(warm)==rows)
        z=sets(new,warm);test("current shifted exact public target retraction",z==expected_targets(rows,negative))
        observed["new_altered"]=show(z)
        fresh=d/"fresh.db";put(new,fresh,"index","altered.scip")
        test("altered warm/fresh exact persisted graph",graph(warm)==graph(fresh))
        test("altered repeated no-op",not put(new,warm,"sync","altered.scip")["published"])
        test("genuine artifact restore publishes",put(new,warm,"sync","compiler.scip")["published"])
        test("restored actual genuine declarations including explicit not implicit constructor",ids(warm)==new_ids)
        z=sets(new,warm);test("genuine public exact qualified edges",z==expected_targets(rows,new_ids))
        observed["new_genuine"]=show(z)
        fresh2=d/"fresh-genuine.db";put(new,fresh2,"index","compiler.scip")
        test("genuine restored warm/fresh exact persisted graph",graph(warm)==graph(fresh2))
        test("genuine repeated no-op",not put(new,warm,"sync","compiler.scip")["published"])
        p=root/"ledger/Wallet.java";p.write_bytes(b"// moved declaration line\n"+p.read_bytes());before_graph=graph(warm)
        err=cmd(new,warm,"sync",root,"--scip",artifacts/"compiler.scip",ok=False)
        test("actual stale compiler artifact rejected atomically", "changed source with unchanged SCIP document" in err and graph(warm)==before_graph)
        test("regenerated moved source publishes",put(new,warm,"sync","moved.scip")["published"])
        test("moved actual declaration census",ids(warm)==moved)
        z=sets(new,warm);test("moved actual exact public targets",z==expected_targets(rows,moved))
        observed["new_moved"]=show(z)
        fresh3=d/"fresh-moved.db";put(new,fresh3,"index","moved.scip")
        test("moved warm/fresh exact persisted graph",graph(warm)==graph(fresh3))
        test("moved repeated no-op",not put(new,warm,"sync","moved.scip")["published"])
        cmd(new,warm,"sync",root,"--no-scip-guard")
        test("explicit authority removal clears stored compiler identities",not ids(warm) and not ref_rows(warm))
        fresh4=d/"fresh-no-authority.db";cmd(new,fresh4,"index",root)
        test("removed authority agrees with fresh source-only graph",graph(warm)==graph(fresh4))
        test("exact binary identities unchanged",sha(old)==before and sha(new)==after)
    return {"previous_cli_sha256":before,"candidate_cli_sha256":after,"stage":stage,
            "artifact_receipt_sha256":sha(artifacts/"compiler.json"),
            "source_cases":observed,"checks":checks,"script_sha256":sha(__file__),
            "scope":"Actual public source navigation from authenticated source-built official compiler + actual official aggregate; one separate altered artifact. No original parity or runtime credit."}
if __name__=="__main__":
    p=argparse.ArgumentParser()
    for n in ("old","new","artifacts","out"):p.add_argument(n,type=Path)
    p.add_argument("--stage",action="store_true");p.add_argument("--baseline",action="store_true")
    a=p.parse_args();r=measure(a.old,a.new,a.artifacts,a.stage,a.baseline)
    a.out.write_text(json.dumps(r,indent=2)+"\n")
    print(len(r["checks"]))
