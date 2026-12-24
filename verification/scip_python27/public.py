"""Public exact SCIP navigation on authentic and separately altered Python inputs."""
import argparse,hashlib,json,os,shutil,sqlite3,subprocess,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def measure(old,new,artifacts,stage=False,baseline=False):
    old,new,artifacts=map(lambda p:Path(p).resolve(),(old,new,artifacts))
    witness=json.loads((artifacts/"compiler.json").read_bytes())
    for name,digest in witness["fixture_sha256"].items():assert sha(H/"fixture"/name)==digest
    for name,digest in witness["artifacts_sha256"].items():assert sha(artifacts/name)==digest
    assert witness["producer_sha256"]==sha(H/"produce.py") and witness["alter_sha256"]==sha(H/"alter.mjs")
    assert witness["tampered"]["encoding"]==0 and witness["controlled_literal_result"]==0
    before,after=map(sha,(old,new));results={};checks=[]
    def test(name,cond):
        assert cond,name
        checks.append(name)
    source_names=("direct","wrapped","captured","own","peer","held","rate","utf")
    ex={
        "direct":{("ledger.py",1,"settle_invoice","calls",3,38)},
        "wrapped":{("ledger.py",1,"settle_invoice","calls",4,39)},
        "captured":{("ledger.py",1,"settle_invoice","references",5,23)},
        "own":{("ledger.py",3,"Ledger","references",6,36),("ledger.py",5,"charge","references",6,43)},
        "peer":{("ledger.py",7,"Peer","references",7,36),("ledger.py",9,"charge","calls",7,41)},
        "held":{("ledger.py",3,"Ledger","references",8,19),("ledger.py",5,"charge","references",8,26)},
        "rate":{("ledger.py",11,"RATE","references",9,19)},
        # Actual official emitter supplies unspecified encoding for an astral
        # line. Its positions must be withheld rather than guessed.
        "utf":set(),
    }
    now={k:set(v) for k,v in ex.items()}
    now["own"].remove(("ledger.py",5,"charge","references",6,43))
    now["own"].add(("ledger.py",5,"charge","calls",6,43))
    moved={k:{(p,line+1,n,kind,sl,col)for p,line,n,kind,sl,col in v}for k,v in now.items()}
    negative={k:set(v)for k,v in now.items()}
    for k in ("direct","wrapped","captured"):negative[k]=set()
    with tempfile.TemporaryDirectory(prefix="cw-python27-")as d:
        d=Path(d);root=d/"project";shutil.copytree(H/"fixture",root)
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
            return {(by[v["to"]["id"]]["filePath"],by[v["to"]["id"]]["startLine"],by[v["to"]["id"]]["name"],v["kind"],v["line"],v["column"])for v in x["edges"]if v["from"]["id"]==x["root"]["id"]and v["provenance"]=="scip"}
        def sets(e,db):return {k:targets(e,db,k)for k in source_names}
        def put(e,db,op,artifact):return cmd(e,db,op,root,"--scip",artifacts/artifact)
        def show(v):return {k:sorted(x)for k,x in v.items()}
        warm=d/"warm.db"
        old_good=put(old,warm,"index","compiler.scip")
        observed=sets(old,warm);test("previous genuine producer exact source sets",observed==ex)
        results["old_genuine"]=show(observed)
        old_bad=put(old,warm,"sync","altered.scip")
        observed=sets(old,warm);test("previous altered definition still binds recursive body span",observed==ex)
        results["old_altered"]=show(observed)
        if baseline:
            test("baseline binary unchanged",before==sha(old))
            return {"previous_cli_sha256":before,"artifact_receipt_sha256":sha(artifacts/"compiler.json"),
                    "source_cases":results,"checks":checks,"script_sha256":sha(__file__),"scope":"Observed actual previous compiler/source behavior, no candidate credit."}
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
        observed=sets(new,warm);test("altered definition removes only exact disputed target",observed==negative)
        results["new_altered"]=show(observed)
        test("raw compiler references remain but displaced definition is not pinned",any(r[4]==witness["tampered"]["fullRawSymbol"]for r in graph(warm)["ref"]) and all(r[5]!=witness["tampered"]["fullRawSymbol"]for r in graph(warm)["node"]))
        fresh1=d/"fresh-negative.db";put(new,fresh1,"index","altered.scip")
        test("negative warm/fresh exact all graph rows",graph(warm)==graph(fresh1))
        test("negative repeated no-op",not put(new,warm,"sync","altered.scip")["published"])
        put(new,warm,"sync","compiler.scip")
        actual=sets(new,warm);test("genuine compiler exact direct/parenthesized/attribute versus captured sets",actual==now)
        results["new_genuine"]=show(actual)
        prefix="scip-python python codeweave-python27 1.0.0 ledger/"
        ids={(r[1],r[3]):r[5]for r in graph(warm)["node"]if r[2]=="ledger.py" and r[1] in ("charge","settle_invoice","RATE")}
        test("complete declaration identities include distinct same-named receivers",ids=={("settle_invoice",1):prefix+"settle_invoice().",("charge",5):prefix+"Ledger#charge().",("charge",9):prefix+"Peer#charge().",("RATE",11):prefix+"RATE."})
        fresh2=d/"fresh-genuine.db";put(new,fresh2,"index","compiler.scip")
        test("genuine warm/fresh exact all graph rows",graph(warm)==graph(fresh2))
        test("genuine repeated no-op",not put(new,warm,"sync","compiler.scip")["published"])
        snap=graph(warm);bad=d/"invalid.scip";bad.write_bytes(b"\x0b")
        err=cmd(new,warm,"sync",root,"--scip",artifacts/"compiler.scip","--scip",bad,ok=False)
        test("malformed compiler corpus preserves prior archive","invalid SCIP" in err and graph(warm)==snap)
        src=root/"ledger.py";src.write_bytes(b"# moved one declaration line\n"+src.read_bytes())
        err=cmd(new,warm,"sync",root,"--scip",artifacts/"compiler.scip",ok=False)
        test("same artifact with edited source cannot publish","SCIP" in err and graph(warm)==snap)
        put(new,warm,"sync","moved.scip")
        actual=sets(new,warm);test("genuinely regenerated artifact moves every expected endpoint",actual==moved)
        results["new_moved"]=show(actual)
        fresh3=d/"fresh-moved.db";put(new,fresh3,"index","moved.scip")
        test("moved warm/fresh all graph rows",graph(warm)==graph(fresh3))
        test("moved repeated no-op",not put(new,warm,"sync","moved.scip")["published"])
        cmd(new,warm,"sync",root,"--no-scip-guard")
        test("explicit authority removal clears stored compiler identities",all(r[5] is None for r in graph(warm)["node"]) and all(r[4]is None for r in graph(warm)["ref"]))
        fresh4=d/"fresh-no-authority.db";cmd(new,fresh4,"index",root)
        test("removed authority agrees with fresh source-only graph",graph(warm)==graph(fresh4))
        test("binary input hashes unchanged",before==sha(old)and after==sha(new))
    return {"previous_cli_sha256":before,"candidate_cli_sha256":after,"stage":stage,"artifact_receipt_sha256":sha(artifacts/"compiler.json"),"source_cases":results,"checks":checks,"script_sha256":sha(__file__),"scope":"Actual public static source navigation. Genuine pinned compiler and separately shifted definition; unspecified astral encoding correctly abstains, not runtime proof."}
if __name__=="__main__":
    p=argparse.ArgumentParser()
    for n in ("old","new","artifacts","out"):p.add_argument(n,type=Path)
    p.add_argument("--stage",action="store_true");p.add_argument("--baseline",action="store_true")
    a=p.parse_args();r=measure(a.old,a.new,a.artifacts,a.stage,a.baseline)
    a.out.write_text(json.dumps(r,indent=2)+"\n")
    print(len(r["checks"]))
