#!/usr/bin/env python3
"""Exercise public indexing on real Kotlin syntax, checking destination owner and line (no compiler execution)."""
import argparse,json,sqlite3,subprocess,tempfile
from pathlib import Path
src="""package qa
interface Ledger {
    fun post(): Int
}
class Debit : Ledger {
    override fun post(): Int = 1
}
class Credit : Ledger {
    override fun post(): Int = 2
}
fun makeLedger(): Credit = Credit()
fun settle(amount: Int, x: Credit) {
    val z = Debit()
    val note = "платёж 💶"; z.post() // want:Debit
    if (amount > 0) {
        val z = Credit()
        z.post() // want:Credit
    }
    z.post() // want:Debit
    x.post() // want:Credit
    val known: Debit = Debit()
    known.post() // want:Debit
    val fromFactory = makeLedger()
    fromFactory.post() // unknown:factory
    var swapped: Ledger = Debit()
    swapped = Credit()
    swapped.post() // unknown:mutable
    listOf(Credit()).forEach { z -> z.post() } // unknown:lambda
}
"""
def run(b):
    with tempfile.TemporaryDirectory() as w:
        w=Path(w);d=w/'sources';d.mkdir();(d/'Invoice.kt').write_text(src);db=w/'graph.db'
        subprocess.run([b,'--db',db,'--repo','billing','index',d],stdout=subprocess.PIPE,check=True)
        with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as c:
            rows=c.execute("SELECT e.line,t.qname,e.provenance FROM edge e JOIN node t ON t.id=e.dst AND e.repo=t.repo WHERE e.repo='billing' AND e.kind='calls' AND t.name='post'").fetchall()
        check={}
        for i,line in enumerate(src.splitlines(),1):
            if ' // want:' in line:
                owner=line.split(' // want:')[1];dest='qa::'+owner+'::post';actual={t for l,t,p in rows if l==i and p=='heuristic'}
                assert actual=={dest},(i,line,actual,rows)
                check[str(i)]='inferred '+dest
            if ' // unknown:' in line:
                why=line.split(' // unknown:')[1];actual={t for l,t,p in rows if l==i}
                assert not actual,(i,line,actual,rows);check[str(i)]='abstained '+why
        return {'independent':'synthetic, valid Kotlin; static declarations, not compiled runtime targets','results':check}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);print(json.dumps(run(p.parse_args().binary.resolve()),indent=2))
