#!/usr/bin/env python3
"""Check both complete signed 260-case ledgers against regenerated unmodified WASM observations."""
import argparse,hashlib,importlib.util,json,subprocess
from pathlib import Path
H=Path(__file__).resolve().parent
script=H.parent/'c_family_rules/verify_recovery.py'
spec=importlib.util.spec_from_file_location('fields',script);F=importlib.util.module_from_spec(spec);spec.loader.exec_module(F)
KEY='kernel-ccpp-parity.test.ts:173'
def run(fresh,before,after):
    shards=sorted((F.TESTS/'vitest-corpus').iterdir());assert len(shards)==7 and [p.name for p in shards]==sorted(x.name for x in fresh.iterdir())
    assert all(f.read_bytes()==(fresh/f.name).read_bytes() for f in shards)
    inputs=[json.loads(line)for f in shards if f.suffix=='.jsonl' for line in f.read_text().splitlines()]
    assert len(inputs)==len({r['id'] for r in inputs})==260 and len({r['lang']for r in inputs})==19
    assert all(F.digest(c['source'].encode())==c['sha256']and c['errors']==[]for c in inputs)
    old,a=F.measure(inputs,before);new,b=F.measure(inputs,after)
    expected=H.parent/'native_dialects/phase16-differences.json';assert F.digest(expected.read_bytes())=='856d24b73a9fdba7452ff8a7df22fdca5dd99b0290adfa4483bbf0d1cf287a22'
    assert a==json.loads(expected.read_bytes())
    original,= (r for r in inputs if r['id']==KEY)
    assert original['sha256']=='7a3fcd2ec157cfa11cc0d24da6fce0570d410ccd8524cb4987c04d797854d875' and any(r[1:3]==['it.operator*','calls']for r in original['refs'])
    assert sorted(k for k in a.keys()|b.keys() if a.get(k)!=b.get(k))==[KEY] and KEY not in b and 'parse_error' in a[KEY]
    return dict(note='Historical projection is identical in both engines: node/edge signed multiset, six reference fields, no explicit source path; new origin evidence is separate.',
        source={k:original[k] for k in ['id','path','sha256','test']},sources={p.name:F.digest(p.read_bytes())for p in shards},
        before=old,after=new,removed_actual=a[KEY],unchanged_signed_disagreements=len(b),harness_sha256=[F.digest(Path(__file__).read_bytes()),F.digest(script.read_bytes())]),b
if __name__=='__main__':
    a=argparse.ArgumentParser()
    for k in ('fresh','before','after','output'):a.add_argument(k,type=Path)
    p=a.parse_args();d,b=run(p.fresh.resolve(),p.before.resolve(),p.after.resolve());p.output.write_text(json.dumps(d,indent=2)+'\n')
    assert b==json.loads((F.TESTS/'vitest-known-differences.json').read_bytes()),'observations known; live expected ledger needs independent review before updating'
