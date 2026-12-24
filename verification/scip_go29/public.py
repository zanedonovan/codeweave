"""Actual public Go SCIP source navigation, and a distinct shifted definition."""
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

def sha(p):
    with open(p,"rb") as f:
        return hashlib.file_digest(f,"sha256").hexdigest()

def measure(old,new,artifacts,stage=False,baseline=False):
    old,new,artifacts=map(lambda p:Path(p).resolve(),(old,new,artifacts))
    witness=json.loads((artifacts/"compiler.json").read_bytes())
    for name,digest in witness["fixture_sha256"].items():
        assert sha(H/"fixture"/name)==digest
    for name,digest in witness["artifacts_sha256"].items():
        assert sha(artifacts/name)==digest
    assert witness["producer_sha256"]==sha(H/"produce.py")
    assert witness["alter_sha256"]==sha(H/"alter.mjs")
    assert witness["tampered"]["encoding"]==1 and all(c["rc"]==0 for c in witness["compiler"])
    assert witness["tampered"]["line"]==8 and witness["tampered"]["originalColumn"]==16 and witness["tampered"]["alteredRecursiveColumn"]==66
    before,after=map(sha,(old,new));results={};checks=[]
    def test(name,cond):
        assert cond,name
        checks.append(name)
    # Exact observed old public source sets, not fabricated persisted call rows.
    ex={
        "Direct":{("ledger.go",10,"Scalar","calls",3,27)},
        "Wrapped":{("ledger.go",10,"Scalar","calls",4,29)},
        "WalletCall":{("ledger.go",8,"Pay","calls",5,42),("ledger.go",3,"Wallet","references",5,18)},
        "PeerCall":{("ledger.go",9,"Pay","calls",6,37),("ledger.go",4,"Peer","references",6,16)},
        "InterfaceCall":{("ledger.go",5,"Payer","references",7,21),("ledger.go",5,"Pay","references",7,43)},
        "Held":{("ledger.go",8,"Pay","references",8,45),("ledger.go",3,"Wallet","references",8,12)},
        "Capture":{("ledger.go",10,"Scalar","references",9,38)},
        "Arg":{("ledger.go",10,"Scalar","references",10,29),("ledger.go",11,"Take","calls",10,24)},
        "Convert":{("ledger.go",12,"Rate","references",11,36),("ledger.go",6,"Token","references",11,15),("ledger.go",6,"Token","references",11,30)},
        "Indirect":{("ledger.go",13,"Callback","references",12,29)},
        "Local":set(),
    }
    negative={k:{v for v in rows if not(v[0]=="ledger.go" and v[1]==8 and v[2]=="Pay")} for k,rows in ex.items()}
    moved={k:{(p,line+1,n,kind,sl,col) for p,line,n,kind,sl,col in rows} for k,rows in ex.items()}
    prefix="scip-go gomod example.invalid/ledger v1.2.3 `example.invalid/ledger`/"
    definition_rows={
        ("Wallet",3):"Wallet#",("Peer",4):"Peer#",("Payer",5):"Payer#",
        ("Pay",5):"Payer#Pay.",("Token",6):"Token#",("Pay",8):"Wallet#Pay().",
        ("Pay",9):"Peer#Pay().",("Scalar",10):"Scalar().",("Take",11):"Take().",
        ("Rate",12):"Rate.",("Callback",13):"Callback.",
    }
    with tempfile.TemporaryDirectory(prefix="cw-go29-public-") as dirname:
        d=Path(dirname);root=d/"project";shutil.copytree(H/"fixture",root)
        def cmd(exe,db,*args,ok=True):
            env={**os.environ}
            if exe==old:env["LLVM_PROFILE_FILE"]=os.devnull
            p=subprocess.run([exe,"--repo","r","--db",db,*args],env=env,capture_output=True,timeout=60)
            if ok:
                assert p.returncode==0,p.stderr.decode()[-1500:]
                return json.loads(p.stdout)
            assert p.returncode!=0
            return p.stderr.decode()
        def graph(db):
            fields={"repo":"id,revision","node":"id,name,path,start_line,end_line,scip",
                    "ref":"src,kind,line,col,scip","edge":"src,dst,kind,line,col,provenance"}
            with sqlite3.connect(f"file:{db}?mode=ro",uri=True)as c:
                q={t:c.execute(f"select {s} from {t} order by {s}").fetchall()for t,s in fields.items()}
            assert len({r[0]for r in q["node"]})==len(q["node"])
            return q
        def targets(e,db,name):
            x=cmd(e,db,"callees",name)
            by={n["id"]:n for n in x["nodes"]}
            return {(by[v["to"]["id"]]["filePath"],by[v["to"]["id"]]["startLine"],by[v["to"]["id"]]["name"],v["kind"],v["line"],v["column"]) for v in x["edges"] if v["from"]["id"]==x["root"]["id"] and v["provenance"]=="scip"}
        def sets(e,db):
            return {k:targets(e,db,k)for k in ex}
        def put(e,db,op,artifact):
            return cmd(e,db,op,root,"--scip",artifacts/artifact)
        def show(v):
            return {k:sorted(x)for k,x in v.items()}
        def ids(db):
            return {(r[2],r[1],r[3]):r[5] for r in graph(db)["node"] if r[5] is not None}
        want_ids={("ledger.go",*k):prefix+v for k,v in definition_rows.items()}
        want_ids.update({("cart.go",name,row):prefix+name+"()." for row,name in enumerate(ex,3)})
        assert len(want_ids)==22
        warm=d/"warm.db"
        old_good=put(old,warm,"index","compiler.scip")
        observed=sets(old,warm)
        test("previous genuine producer exact source sets",observed==ex)
        test("previous genuine distinct raw declaration IDs",ids(warm)==want_ids)
        results["old_genuine"]=show(observed)
        old_bad=put(old,warm,"sync","altered.scip")
        observed=sets(old,warm)
        test("previous altered definition still binds its recursive body span",observed==ex and ids(warm)==want_ids)
        results["old_altered"]=show(observed)
        if baseline:
            test("baseline binary unchanged",before==sha(old))
            return {"previous_cli_sha256":before,"artifact_receipt_sha256":sha(artifacts/"compiler.json"),
                    "source_cases":results,"checks":checks,"script_sha256":sha(__file__),
                    "scope":"Actual prior compiler/source behavior; no candidate credit."}
        if stage:
            warm=d/"stage.db";put(new,warm,"index","altered.scip")
        else:
            pinned=sqlite3.connect(f"file:{warm}?mode=ro",uri=True)
            pinned.execute("BEGIN");rev=pinned.execute("select revision from repo where id='r'").fetchone()[0]
            assert rev==old_bad["revision"]
            upgrade=put(new,warm,"sync","altered.scip")
            test("same source and same altered artifact republish on derivation upgrade",
                 upgrade["published"] and upgrade["revision"]!=rev and not upgrade["sourceChanges"]["modified"])
            test("held old reader preserves previous revision",pinned.execute("select revision from repo where id='r'").fetchone()[0]==rev)
            pinned.close()
        observed=sets(new,warm)
        test("altered definition removes only exact disputed receiver target",observed==negative)
        results["new_altered"]=show(observed)
        test("raw compiler references remain but displaced definition is not pinned",
             any(r[4]==witness["tampered"]["fullRawSymbol"]for r in graph(warm)["ref"])
             and all(r[5]!=witness["tampered"]["fullRawSymbol"]for r in graph(warm)["node"]))
        test("other exact raw declaration identities retained",ids(warm)=={k:v for k,v in want_ids.items() if k!=("ledger.go","Pay",8)})
        fresh1=d/"fresh-negative.db";put(new,fresh1,"index","altered.scip")
        test("negative warm/fresh exact graph rows",graph(warm)==graph(fresh1))
        test("negative repeated no-op",not put(new,warm,"sync","altered.scip")["published"])
        put(new,warm,"sync","compiler.scip")
        actual=sets(new,warm)
        test("genuine compiler exact call/value/type/receiver sets unchanged",actual==ex)
        test("complete declaration identities include real interface term distinct from receiver methods",ids(warm)==want_ids)
        results["new_genuine"]=show(actual)
        fresh2=d/"fresh-genuine.db";put(new,fresh2,"index","compiler.scip")
        test("genuine warm/fresh exact graph rows",graph(warm)==graph(fresh2))
        test("genuine repeated no-op",not put(new,warm,"sync","compiler.scip")["published"])
        snap=graph(warm);bad=d/"invalid.scip";bad.write_bytes(b"\x0b")
        err=cmd(new,warm,"sync",root,"--scip",artifacts/"compiler.scip","--scip",bad,ok=False)
        test("malformed compiler corpus preserves prior archive","invalid SCIP" in err and graph(warm)==snap)
        src=root/"ledger.go";src.write_bytes(b"// moved declaration line\n"+src.read_bytes())
        err=cmd(new,warm,"sync",root,"--scip",artifacts/"compiler.scip",ok=False)
        test("same artifact with edited source cannot publish","SCIP" in err and graph(warm)==snap)
        put(new,warm,"sync","moved.scip")
        actual=sets(new,warm)
        test("genuinely regenerated artifact moves every expected endpoint",actual==moved)
        results["new_moved"]=show(actual)
        fresh3=d/"fresh-moved.db";put(new,fresh3,"index","moved.scip")
        test("moved warm/fresh exact graph rows",graph(warm)==graph(fresh3))
        test("moved repeated no-op",not put(new,warm,"sync","moved.scip")["published"])
        cmd(new,warm,"sync",root,"--no-scip-guard")
        test("explicit authority removal clears stored compiler identities",
             all(r[5]is None for r in graph(warm)["node"]) and all(r[4]is None for r in graph(warm)["ref"]))
        fresh4=d/"fresh-no-authority.db";cmd(new,fresh4,"index",root)
        test("removed authority agrees with fresh source-only graph",graph(warm)==graph(fresh4))
        test("binary input hashes unchanged",before==sha(old) and after==sha(new))
    return {"previous_cli_sha256":before,"candidate_cli_sha256":after,"stage":stage,
            "artifact_receipt_sha256":sha(artifacts/"compiler.json"),"source_cases":results,
            "checks":checks,"script_sha256":sha(__file__),
            "scope":"Static actual public source navigation, authentic pinned producer and separate shifted definition. Actual scip-go interface method term remains a reference, no runtime dispatch."}

if __name__=="__main__":
    p=argparse.ArgumentParser()
    for n in ("old","new","artifacts","out"):p.add_argument(n,type=Path)
    p.add_argument("--stage",action="store_true");p.add_argument("--baseline",action="store_true")
    a=p.parse_args();r=measure(a.old,a.new,a.artifacts,a.stage,a.baseline)
    a.out.write_text(json.dumps(r,indent=2)+"\n")
    print(len(r["checks"]))
