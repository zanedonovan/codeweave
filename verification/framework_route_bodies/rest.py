#!/usr/bin/env python3
"""Replay 20 pinned Spring, Rust, Laravel, Rails and ASP.NET bodies."""
import argparse,json
from pathlib import Path
import run
LINES={848,860,873,1701,1061,1068,1078,1091,1098,1105,1728,807,814,820,1676,831,838,1688,1423,1739}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('probe',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    r=run.measure(a.upstream.resolve(),a.probe.resolve(),lines=LINES,case_count=20,sites_count=39,aliases=tuple('../src/resolution/frameworks/'+n for n in ("java","rust","laravel","ruby","csharp")))
    r['sources']['verification/framework_route_bodies/rest.py']=run.base.digest(Path(__file__))
    a.out.write_text(json.dumps(r,indent=2,ensure_ascii=False)+'\n')
    for key in ['reference','rust']:print(key,sum(c[key]['status']=='passed' for c in r['cases']),'/20')
    bad=[x for x in r['cases'] if any(x[k]['status']!='passed' for k in ['reference','rust'])]
    if bad:print(bad);raise SystemExit(1)
