"""Finite adjudications only: exact fixture bytes, full original natural edges, and active controls."""
import hashlib
import json
from pathlib import Path
from check_reference import PIN

POLICY_FILE=Path(__file__).resolve().parent/"semantic/policy-v1.json"
POLICY_SHA256="71358349ff74f3766286b703aa9d3bf1b6d36e0995e481dfe701452e27e5c9e8"
def need(ok,message):
    if not ok:raise ValueError(message)
def key(x):return json.dumps(x,sort_keys=True,ensure_ascii=False,separators=(",",":"))
def digest(b):return hashlib.sha256(b).hexdigest()
def policy():
    raw=POLICY_FILE.read_bytes();need(digest(raw)==POLICY_SHA256,"semantic policy changed without source review")
    d=json.loads(raw);need(d["reference"]==PIN,"unreviewed semantic reference")
    return d["cases"]
def assess(receipt,sha,*,plan_loader=policy,policy_sha256=POLICY_SHA256,variant_check=None):
    """Match actual control observations to immutable independently specified expectations."""
    plans=plan_loader()
    need(receipt["reference"]==PIN and receipt["binary_sha256"]==sha and receipt["policy_sha256"]==policy_sha256,"semantic evidence provenance mismatch")
    rows=receipt["cases"];need([r["id"] for r in rows]==[p["id"] for p in plans],"semantic project inventory changed")
    by_domain={};failures=[];accepted=[]
    for p,r in zip(plans,rows,strict=True):
        label=p["id"]
        need(r["source_sha256"]==p["inputs"] and r["suite"]==p["suite"] and r["test"]==p["test"],f"{label}: changed fixture binding")
        good=True
        observed=r["variants"];need(len(observed)==len(p["variants"])>=2,f"{label}: missing discriminating controls")
        for v,o in zip(p["variants"],observed,strict=True):
            need(o["name"]==v["name"] and o["inputs"]==v["inputs"],f"{label}: changed control bytes")
            if variant_check is not None:
                issues=variant_check(label,v,o)
                if issues:good=False;failures.extend(issues)
                continue
            need([c["edge"] for c in o['checks']]==[c['edge'] for c in v['checks']],f"{label}: changed control selection")
            for actual,control in zip(o["checks"],v["checks"],strict=True):
                if not(actual["endpoints_present"] is True and actual["public_root_exact"] is True and actual["graph"] is control["present"] and actual["public"] is control["present"]):
                    good=False;failures.append(f"{label}/{v['name']}: missing or contrary mandatory graph/CLI evidence: {control['edge']}")
        need(r["domains"].keys()==p["reference_domains"].keys(),f"{label}: changed comparison domains")
        for name,expected in p["reference_domains"].items():
            obs=r["domains"][name];need(obs["reference"]==expected,f"{label}: pinned reference pair set changed")
            all_keys={key(e) for e in expected};missing={key(e) for e in obs["missing"]}
            need(len(all_keys)==len(expected) and len(missing)==len(obs["missing"]) and missing<=all_keys,f"{label}: invalid natural-pair measurements")
            allowed={key(x['pair']) for x in p["omissions"] if name in x["domains"]}
            need(allowed<=all_keys and allowed,f"{label}: invalid mandatory policy scope")
            # A previously forbidden source claim reappearing is a regression, not improved raw parity.
            if not allowed<=missing:
                good=False;failures.append(f"{label}/{name}: a source-rejected direct relationship reappeared")
            raw=obs["raw_facts"]
            need(raw["reference"]==len(expected) and raw["exact"]==len(expected)-len(missing) and raw["exact"]<=raw["relaxed"]<=len(expected),f"{label}: invalid second measurement")
            sample=raw["example_not_found"]
            need((sample is None)==(raw["reference"]==raw["relaxed"]) and (sample is None or key(sample) in missing),f"{label}: invalid reported reference witness")
            by_domain[(p["bundle"],p["suite"],p["test"],name)]=(raw,missing,allowed if good else set())
        if good:accepted.extend(dict(case=label,**row) for row in p["omissions"])
        if not good:   # Invalidate earlier domains too if any later check failed.
            for name in p["reference_domains"]:
                k=(p["bundle"],p["suite"],p["test"],name);n,m,_=by_domain[k];by_domain[k]=(n,m,set())
    return by_domain,accepted,failures
