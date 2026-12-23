#!/usr/bin/env python3
"""Replay 260 real independent WASM inputs on the two actual native binaries."""
import sys,json,hashlib,importlib.util
from pathlib import Path
H=Path(__file__).resolve().parent
src=H.parent/'c_family_rules/verify_recovery.py'
spec=importlib.util.spec_from_file_location('reference_fields',src)
R=importlib.util.module_from_spec(spec);spec.loader.exec_module(R)
def run(fresh,old,new):
    shards=sorted((R.TESTS/'vitest-corpus').iterdir())
    assert len(shards)==7 and [p.name for p in shards]==sorted(x.name for x in fresh.iterdir())
    assert all(p.read_bytes()==(fresh/p.name).read_bytes() for p in shards)
    cases=[json.loads(l)for p in shards if p.suffix=='.jsonl' for l in p.read_text().splitlines()]
    assert len(cases)==len({r['id'] for r in cases})==260 and len({r['lang']for r in cases})==19
    before,a=R.measure(cases,old);after,b=R.measure(cases,new)
    assert a==json.loads((src.parent/'phase14-corrected-differences.json').read_bytes())
    changed=sorted(k for k in a.keys()|b.keys() if a.get(k)!=b.get(k))
    assert changed==['extraction.test.ts:3088'], changed
    id=changed[0];origin,=filter(lambda c:c['id']==id,cases)
    assert 'parse_error' in a[id] and set(b[id])=={'nodes'} and len(b[id]['nodes'])==6
    notes={row[2]:row[-1] for count,row in b[id]['nodes'] if count==1}
    assert [notes[n]['returnType'] for n in ('vertexShader','fragmentShader','computeBlur')]==['VertexOut','float4','void']
    assert [notes[n]['metalStage'] for n in ('vertexShader','fragmentShader','computeBlur')]==['vertex','fragment','kernel']
    report=dict(reference=R.json.loads((fresh/'manifest.json').read_bytes())['revision'],case=id,source_sha256=origin['sha256'],shards_sha256={f.name:R.digest(f.read_bytes()) for f in shards},before=before,after=after,changed=changed,actual=b[id],harness_sha256={str(x.relative_to(H.parents[1])):R.digest(x.read_bytes()) for x in [Path(__file__),src]})
    return report,b
if __name__=='__main__':
    fresh,old,new,out=map(lambda s:Path(s).resolve(),sys.argv[1:]);report,b=run(fresh,old,new)
    historical=H/'phase16-differences.json';assert R.digest(historical.read_bytes())=='856d24b73a9fdba7452ff8a7df22fdca5dd99b0290adfa4483bbf0d1cf287a22'
    assert b==json.loads(historical.read_bytes())
    out.write_text(json.dumps(report,indent=2,ensure_ascii=False)+'\n')
    print(report['before']['exact'],report['after']['exact'],report['changed'])
