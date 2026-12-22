#!/usr/bin/env python3
"""Semantic set overlap on pinned inputs, not ground truth or token savings."""
import argparse,hashlib,json,sqlite3
from collections import Counter
from pathlib import Path
def data(db,isrust,repo):
    c=sqlite3.connect(db.resolve().as_uri()+"?mode=ro",uri=True)
    def rows(q):return c.execute(q+" WHERE repo=?" if isrust else q,(repo,) if isrust else ())
    ns={id:(f,k,n,b,e) for id,f,k,n,b,e in rows("select id,path,kind,name,start_line,end_line from node" if isrust else "select id,file_path,kind,name,start_line,end_line from nodes")}
    es=list(rows("select src,dst,kind,line from edge" if isrust else "select source,target,kind,line from edges"))
    fs={f for (f,) in rows("select path from file" if isrust else "select path from files")}
    c.close()
    assert fs
    return (fs,set(ns.values()),{(ns[a],k,ns[b],l or 0) for a,b,k,l in es},len(ns),len(es))
def digest(rows):return hashlib.sha256(json.dumps(sorted(rows),ensure_ascii=False,separators=(",",":")).encode()).hexdigest()
def side(v):
    f,n,e,nr,er=v
    return {"files":len(f),"node_rows":nr,"edge_rows":er,"unique_natural_nodes":len(n),"unique_edge_sites":len(e),"nodes_sha256":digest(n),"edge_sites_sha256":digest(e),"edge_sites_by_kind":dict(sorted(Counter(x[1] for x in e).items()))}
def labels(v):
    pairs={(s[0],s[2],d[0],d[2]) for s,k,d,l in v[2] if k=="calls"}
    b="workflow/billing.py"; ck="workflow/checkout.py"; tc="workflow/test_checkout.py"
    uq="src/search/query-utils.ts"; us="src/search/identifier-segments.ts"; up="src/search/query-parser.ts"
    positives=[(b,"settle_invoice",b,"normalize_amount"),(ck,"checkout",b,"settle_invoice"),(tc,"test_invoice",ck,"checkout"),(us,"extractProseCandidates",us,"normalizeProseWord"),(uq,"extractSearchTerms",uq,"getStemVariants"),(uq,"isTestFile",uq,"matchesNonProductionDir"),(up,"parseQuery",up,"unquote"),(uq,"scorePathRelevance",uq,"extractSearchTerms"),(uq,"scorePathRelevance",uq,"isTestFile"),(uq,"scorePathRelevance",uq,"normalizeNameToken")]
    negatives=[(ck,"quote",b,"settle_invoice"),("other/caller.py","missing_binding","other/isolated.py","duplicate_name"),("other/caller.py","missing_binding","other/shadow.py","duplicate_name"),(up,"parseQuery","kernel-parity/torture.R","push"),(uq,"deriveProjectNameTokens","kernel-parity/torture.c","add")]
    return {"unit":"hand-labelled source,destination pair (not repeated sites)","positives":len(positives),"recovered_positives":sum(x in pairs for x in positives),"misses":[x for x in positives if x not in pairs],"negatives":len(negatives),"false_positives":[x for x in negatives if x in pairs],"ignored_file_excluded":"workflow/ignored.py" not in v[0]}
def overlap(a,b):
    a=set(a);b=set(b);return {"upstream_only":len(a-b),"in_both":len(a&b),"port_only":len(b-a)}
p=argparse.ArgumentParser(description=__doc__);p.add_argument("upstream_db",type=Path);p.add_argument("--rust-db",type=Path);p.add_argument("--repo",default="corpus");p.add_argument("--samples",action="store_true");a=p.parse_args()
s=data(a.upstream_db,False,a.repo)
r={"metric":"node=(path,kind,name,startLine,endLine); edge=(sourceNode,kind,targetNode,line-or-zero), sets. Columns, docs, IDs, multiplicity, ranking and metadata NOT compared. No token benchmark.","upstream":side(s),"hand_labels_upstream":labels(s)}
if a.rust_db:
    t=data(a.rust_db,True,a.repo)
    r.update(rust=side(t),hand_labels_rust=labels(t),file_overlap=overlap(s[0],t[0]),node_overlap=overlap(s[1],t[1]),edge_site_overlap=overlap(s[2],t[2]),edge_overlap_by_kind={k:overlap((e for e in s[2] if e[1]==k),(e for e in t[2] if e[1]==k)) for k in sorted({e[1] for e in s[2]|t[2]})})
    if a.samples:
        for i,k in enumerate(("files","nodes","edge_sites")):
            r[k+"_upstream_only_examples"]=sorted(s[i]-t[i])[:15];r[k+"_rust_only_examples"]=sorted(t[i]-s[i])[:15]
print(json.dumps(r,indent=2,ensure_ascii=False))
