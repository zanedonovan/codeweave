#!/usr/bin/env python3
"""Replay 22 pinned Nest, Express and React declaration bodies."""
import argparse,json
from pathlib import Path
import run
LINES={235,243,251,1665,261,278,291,304,321,341,357,369,384,400,413,425,1766,1490,1498,1506,1513,1524}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('probe',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
    r=run.measure(a.upstream.resolve(),a.probe.resolve(),lines=LINES,case_count=22,sites_count=45,aliases=tuple('../src/resolution/frameworks/'+n for n in ('express','nestjs','react')))
    r['sources']['verification/framework_route_bodies/js.py']=run.base.digest(Path(__file__))
    a.out.write_text(json.dumps(r,indent=2,ensure_ascii=False)+'\n')
    for key in ['reference','rust']:print(key,sum(c[key]['status']=='passed' for c in r['cases']),'/22')
    bad=[x for x in r['cases'] if any(x[k]['status']!='passed' for k in ['reference','rust'])]
    if bad:print(bad);raise SystemExit(1)
