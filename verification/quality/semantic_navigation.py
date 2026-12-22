"""One fixed tranche of literal source disagreements, exercised on actual CLI/DB publications."""
import json
import sqlite3
from pathlib import Path

from semantic_policy import assess, digest, key, need, PIN

POLICY=Path(__file__).parent/"semantic/navigation-v1.json"
POLICY_SHA="e62d980bd62dcf1d010f9becb587b96c0d48369cceb4f7c81da378a1cd2dac28"


def plans():
    body=POLICY.read_bytes()
    need(digest(body)==POLICY_SHA, "the reviewed navigation policy changed")
    data=json.loads(body);need(data["reference"]==PIN,"unreviewed navigation reference")
    return data["cases"]


def natural(n):
    return tuple(n[k] for k in ("filePath","kind","name","startLine","endLine"))


def walk(call,tool,root):
    opts=("--depth","1") if tool=="impact" else ("--limit","64")
    result=call(tool,root[2],"--file",root[0],*opts)
    if "root" not in result or result.get("truncated") is not False or natural(result["root"])!=root:
        return None
    ids={}
    for n in result["nodes"]+[result["root"]]:
        need(n["repo"]=="controlled" and (n["id"] not in ids or ids[n["id"]]==natural(n)), "ambiguous public node")
        ids[n["id"]]=natural(n)
    pairs=set()
    for e in result["edges"]:
        a,b=e["from"],e["to"]
        need(a["repo"]==b["repo"]=="controlled" and a["id"] in ids and b["id"] in ids, "foreign or unpublished relationship")
        pairs.add((ids[a["id"]],e["kind"],ids[b["id"]]))
    return pairs


def verified_lexeme(line,l,r):
    raw=line.encode("utf-16-le")
    need(type(l) is int and type(r) is int and 0<=l<r<=len(raw)//2,"invalid lexical evidence bounds")
    return raw[2*l:2*r].decode("utf-16-le")


def observe(v,files,db,graph,labels,nodes,call):
    """Report facts, not whether the candidate matches the selected policy."""
    files_public={};walks={};checks=[];sites=[]
    def published(path):
        if path not in files_public:
            r=call("node","--file",path,"--symbols-only","--limit","64")
            ns=r.get("nodes",[])
            need(r.get("file")==path and r.get("truncated") is False and ns and all(n["repo"]=="controlled" and n["filePath"]==path for n in ns),"incomplete public file inventory: "+path)
            files_public[path]={natural(n) for n in ns}
        return files_public[path]
    for c in v["checks"]:
        a,k,b=c["edge"];a,b=tuple(a),tuple(b);e=a,k,b
        public={}
        for tool in c["via"]:
            root=a if tool=="callees" else b
            cache=(tool,root)
            if cache not in walks:walks[cache]=walk(call,tool,root)
            answers=walks[cache];public[tool]=None if answers is None else e in answers
        checks.append({"edge":c["edge"],"declarations":[a in nodes,b in nodes],
            "public_declarations":[a in published(a[0]),b in published(b[0])],"graph":e in graph,
            "synthesized_by":sorted(name for name,es in labels.items() if e in es),"walks":public})
    for s in v.get("sites",[]):
        n=tuple(s["node"]);path=n[0]; line=files[path].splitlines()[n[3]-1]
        l,r=s["utf16"];lex=verified_lexeme(line,l,r)
        with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as con:
            row,=con.execute("SELECT data FROM file WHERE repo=? AND path=?",("controlled",path))
        records=[item for item in json.loads(row[0])["nodes"] if natural(item)==n]
        facts=[{"utf16":[item["startColumn"],item["endColumn"]],
                "metadata":{f:(item.get("metadata") or {}).get(f) for f in s["metadata"]}}
               for item in records]
        # A syntax-only site must never be treated as a cross-file dispatch target.
        owners=sorted(list(e[0]) for e in graph if e[2]==n and e[1]=="contains")
        links=sorted(e for e in graph if (e[0]==n or e[2]==n) and e[1]!="contains")
        def same_name_callables(inventory):
            return sorted(x for x in inventory if x[0]==path and x[1] in ("function","method") and x[2]==n[2])
        sites.append({"node":s["node"],"literal_text":lex,"public_declaration":n in published(path),
            "records":facts,"owners":owners,"non_containment":links,"same_named_callables":same_name_callables(nodes),
            "public_same_named_callables":same_name_callables(published(path))})
    return {"checks":checks,"sites":sites}


def compare(label,v,o):
    issues=[];cs=v["checks"];actual=o["checks"]
    need([c["edge"] for c in cs]==[c["edge"] for c in actual],label+": changed navigation witness identity")
    for c,a in zip(cs,actual,strict=True):
        expected=c.get("declarations",[True,True]);positive=c["present"]
        need(expected in ([True,True],[True,False],[False,True]) and c["via"],label+": invalid declaration rule")
        for declared,node in zip(expected,(c["edge"][0],c["edge"][2]),strict=True):
            if not declared:
                site=[node[0],"native_registration_site",*node[2:]]
                need(node[1]=="method" and not positive and any(s["node"]==site for s in v.get("sites",[])),
                     label+": ungrounded declaration-absence rule")
        good=key(a["declarations"])==key(expected) and key(a["public_declarations"])==key(expected) and a["graph"] is positive
        good &= key(a["walks"])==key(dict.fromkeys(c["via"],positive))
        if c.get("tag") is not None:good &= a["synthesized_by"]==[c["tag"]]
        if not good:issues.append(f"{label}/{v['name']}: missing exact declaration, typed public walk or source evidence: {c['edge']}")
    sites=v.get("sites",[])
    need([s["node"]for s in o["sites"]]==[s["node"] for s in sites],label+": changed lexical sites")
    for s,a in zip(sites,o["sites"],strict=True):
        if not(a["literal_text"]==s["node"][2] and a["public_declaration"] is True and a["non_containment"]==[] and a["owners"]==[s["owner"]] and
               a["same_named_callables"]==[] and a["public_same_named_callables"]==[] and
               key(a["records"])==key([{"utf16":s["utf16"],"metadata":s["metadata"]}])):
            issues.append(f"{label}/{v['name']}: identifier, tentative site or safety label not proven: {s['node']}")
    return issues


def evaluate(receipt,sha):
    return assess(receipt,sha,plan_loader=plans,policy_sha256=POLICY_SHA,variant_check=compare)


def run(binary,up):
    from run_semantic_pairs import run as live
    return live(binary,up,plan_loader=plans,policy_sha256=POLICY_SHA,observer=observe)
