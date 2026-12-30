#!/usr/bin/env python3
"""Check actual pinned original/candidate responses and preserved main204 controls.

Args: simple historical *actual raw* baseline, new actual simple pair, new
actual guard pair, new actual collision pair. The extended old raw replies
were lost: candidate guard checks use documented invariants and historical
path/name observations, not reconstructed full before JSON.
"""
import json,sys
b,a,g,c=[json.load(open(p)) for p in sys.argv[1:]]
assert b["nativeSha256"]=="f253017bc6f84675f107914030f6632abab6a873b7fe3447f6147e696db6c8ed"
assert b["nativeSha256"]!=a["nativeSha256"]
assert a["nativeSha256"]==g["nativeSha256"]==c["nativeSha256"]
assert b["fixture"]==a["fixture"]
assert b["upstreamSha256"]==a["upstreamSha256"]==g["upstreamSha256"]==c["upstreamSha256"]
assert b["original"]==a["original"]
count=0
def eq(k,x,y):
 global count
 assert x==y,(k,x,y)
 count+=1
def require(k,v):
 global count
 assert v,k
 count+=1
def node(k,r,path,marker=None,qname=None):
 v=r["native"][k]; ns=v["nodes"]
 eq(k+" unique definition",len(ns),1)
 eq(k+" exact path",ns[0]["filePath"],path)
 if marker:require(k+" retained body marker",marker in ns[0]["code"]["text"])
 if qname: eq(k+" qname",ns[0]["qualifiedName"],qname)
 return ns[0]
for k in ("missing-node","bare-node","pinned-node"):
 eq(k+" old native JSON",a["native"][k],b["native"][k])
for k,path,marker in (("pkg-node","pkg/handlers.py","PKG_BODY"),("other-node","other/handlers.py","OTHER_BODY")):
 eq(k+" actual baseline miss",b["native"][k]["nodes"],[])
 node(k,a,path,marker,"persist")
 require(k+" original exact body",marker in a["original"][k])
eq("pkg qualifier equals old exact pinned file",a["native"]["pkg-node"],b["native"]["pinned-node"])
for k,path,root_fn in (("pkg-callers","pkg","serve"),("other-callers","other","other_serve"),("pkg-impact","pkg","serve")):
 require(k+" actual baseline symbol miss",b["native"][k].get("found") is False)
 v=a["native"][k]
 eq(k+" exact root",v["root"]["filePath"],path+"/handlers.py")
 require(k+" exact API caller",any(n["filePath"]==path+"/api.py" and n["name"]==root_fn for n in v["nodes"]))
 require(k+" no foreign graph paths",all(n["filePath"].startswith(path+"/") for n in v["nodes"]))
 require(k+" preserves typed call and import evidence",{"calls","imports"}.issubset({e["kind"] for e in v["edges"]}))
# Existing pinned unqualified node already exposes precisely the actual caller graph.
eq("pkg caller edge identity preserved",a["native"]["pkg-callers"]["edges"],b["native"]["pinned-node"]["nodes"][0]["callers"]["edges"])
for r in (a,g,c):
 for k,v in r["nativeCLI"].items():eq("actual CLI/MCP agreement "+k,v,r["native"][k])

node("root-package",g,"pkg/handlers.py","PKG_BODY")
node("app-root",g,"app/pkg/handlers.py","APP_BODY")
node("correct-file-line",g,"pkg/handlers.py","PKG_BODY")
for k in ("wrong-order","namespace","src-layout-alias","literal-src-unmarked","nested-function",
          "class-method-through-module","mismatched-file","wrong-file-line","missing-qualifier"):
 eq(k+" scoped abstention",g["native"][k]["nodes"],[])
node("existing-class-method",g,"pkg/handlers.py","CLASS_METHOD","Session::request")
node("existing-nested-function",g,"pkg/handlers.py","NESTED_FN","outer::nested")
# Original actually demonstrates why unordered path matching is not copied.
require("original root suffix ambiguity","PKG_BODY" in g["original"]["root-package"] and "APP_BODY" in g["original"]["root-package"])
require("original reversed qualifier accepts wrong owner","PKG_BODY" in g["original"]["wrong-order"])
require("original unproved namespace/src/nested successes",all(marker in g["original"][k] for k,marker in
       [("namespace","NAMESPACE_BODY"),("src-layout-alias","SRC_BODY"),("nested-function","NESTED_FN"),("class-method-through-module","CLASS_METHOD")]))
node("exact-precedence",c,"collision.py","EXACT_QNAME","pkg::handlers::persist")
node("exact-method-pinned",c,"collision.py","EXACT_QNAME","pkg::handlers::persist")
node("module-file-pinned",c,"pkg/handlers.py","PKG_BODY","persist")
eq("bare existing distinct definitions",len(c["native"]["bare-symbol"]["nodes"]),6)
require("bare existing ambiguity",c["native"]["bare-symbol"]["ambiguous"] is True)
print(count,"actual Python package-qualified behavior assertions passed")
