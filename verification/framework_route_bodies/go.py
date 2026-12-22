#!/usr/bin/env python3
"""Replay 13 pinned Go routing fragments and one dependency-declaration body."""
import argparse,json
from pathlib import Path
import run
LINES={933,940,946,954,968,978,989,999,1016,1025,1034,1042,1052,1717}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('probe',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    r=run.measure(a.upstream.resolve(),a.probe.resolve(),lines=LINES,case_count=14,sites_count=23,aliases=tuple('../src/resolution/frameworks/'+n for n in ('go','goframe')))
    r['sources']['verification/framework_route_bodies/go.py']=run.base.digest(Path(__file__))
    a.out.write_text(json.dumps(r,indent=2,ensure_ascii=False)+'\n')
    for key in ['reference','rust']:print(key,sum(c[key]['status']=='passed' for c in r['cases']),'/14')
    bad=[x for x in r['cases'] if any(x[k]['status']!='passed' for k in ['reference','rust'])]
    if bad:print(bad);raise SystemExit(1)
