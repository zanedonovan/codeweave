#!/usr/bin/env python3
"""Compact source-level triage of never-executed LLVM regions and missing branch outcomes.
Input: LLVM JSON export; output is not an alternate denominator. Summary/denominators are in coverage.py."""
import argparse,collections,json
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__);p.add_argument('exported',type=Path);p.add_argument('root',type=Path);p.add_argument('dest',type=Path);a=p.parse_args()
root=a.root.resolve();d=json.loads(a.exported.read_text())['data'][0];report={}
def rel(n):
    path=Path(n).resolve()
    return str(path.relative_to(root)) if path.is_relative_to(root) and 'crates' in path.relative_to(root).parts[:1] else None
for f in d['files']:
    k=rel(f['filename'])
    if k:
        v=report.setdefault(k,{'branches':set(),'regions':set()})
        for b in f['branches']:
            if b[4]==0 or b[5]==0:
                v['branches'].add((b[0],b[1],b[2],b[3],b[4]==0,b[5]==0))
for fn in d.get('functions',[]):
    names=fn.get('filenames',[])
    for r in fn.get('regions',[]):
        if r[4]!=0 or r[7]!=0 or r[5]>=len(names):continue
        k=rel(names[r[5]])
        if k:
            report.setdefault(k,{'branches':set(),'regions':set()})['regions'].add(tuple(r[:4]))
rows={}
for k,v in sorted(report.items()):
    if not v['branches'] and not v['regions']:continue
    rows[k]={'branches':[[l,c,el,ec,('TF' if t and f else 'T' if t else 'F')] for l,c,el,ec,t,f in sorted(v['branches'])],'regions':[list(item) for item in sorted(v['regions'])]}
a.dest.write_text(json.dumps({'format':'regions: [startLine,startCol,endLine,endCol]; branches add missing outcome T/F/TF; deduplicated source locations, not the LLVM denominator','gaps':rows},separators=(',',':'))+'\n')
