"""Fixed prior Python/SCIP source cohort subset, never add denominator rows."""
import hashlib,json,subprocess,sys
from pathlib import Path
H=Path(__file__).resolve().parent
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
S={"scip-adapter":[240,257,275,287],"scip-sync":[110,138,180,205,244,367],"scip-persistence":[51],"scip-derived-bridges":[134,143]}
def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def measure(up,old,new,out):
    up,old,new,out=map(lambda p:Path(p).resolve(),(up,old,new,out))
    before,after=map(lambda p:json.loads(p.read_bytes()),(old,new))
    assert before["upstream"]==after["upstream"]==PIN
    assert before["source_sha256"]==after["source_sha256"] and before["transport_sha256"]==after["transport_sha256"]
    assert before["reference_worker_sha256"]==after["reference_worker_sha256"]
    selected=set();static=0
    for stem,lines in S.items():
        file=stem+".test.ts";raw=subprocess.check_output(["git","-C",up,"show",f"{PIN}:__tests__/{file}"])
        assert hashlib.sha256(raw).hexdigest()==before["source_sha256"][stem]
        rows=json.loads(subprocess.check_output(["node",H.parent/"quality/phase16_sites.cjs",up],input=json.dumps(dict(file=file,source=raw.decode(),lines=lines)).encode()))
        assert len(rows)==len(lines) and all(r.get("parameter_id") is None for r in rows)
        for r in rows:
            key=r["file"],r["line"],r["title"],r["expect_sites"]
            assert key not in selected
            selected.add(key);static+=r["expect_sites"]
    assert len(selected)==13 and static==50
    def select(receipt):
        rows={}
        assert len(receipt["cases"])==24
        for r in receipt["cases"]:
            key=r["file"],r["line"],r["title"],r["expect_sites"]
            if key not in selected:continue
            assert key not in rows and r["reference"]["status"]=="passed" and r["rust"]["status"] in ("passed","failed")
            rows[key]=r
        assert rows.keys()==selected
        return rows
    a,b=map(select,(before,after))
    rows=[dict(file=k[0],line=k[1],title=k[2],expect_sites=k[3],reference=b[k]["reference"],previous=a[k]["rust"],rust=b[k]["rust"])for k in sorted(selected)]
    out.write_text(json.dumps({"upstream":PIN,"previous_full_receipt_sha256":sha(old),"current_full_receipt_sha256":sha(new),"previous_cli_sha256":before["cli_sha256"],"candidate_cli_sha256":after["cli_sha256"],"previous_sdk_sha256":before["sdk_sha256"],"candidate_sdk_sha256":after["sdk_sha256"],"source_sha256":after["source_sha256"],"transport_sha256":after["transport_sha256"],"driver_sha256":sha(__file__),"declaration_sites":13,"static_expect_sites":50,"new_declaration_sites":0,"cases":rows},indent=2)+"\n")
    print(sum(r["previous"]["status"]=="passed"for r in rows),sum(r["rust"]["status"]=="passed"for r in rows),len(rows))
if __name__=="__main__":measure(*sys.argv[1:])
