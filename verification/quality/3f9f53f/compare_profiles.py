"""Reproduce the *overlap-only* raw pass/fail comparison between two frozen QA directories."""
import argparse, hashlib, json
from collections import Counter
from pathlib import Path

def read(path):
    return json.loads(path.read_bytes())
def validated(reference,native,skipped):
    if skipped:
        if reference is not None or native is not None: raise ValueError('Skipped row with a recorded outcome')
    elif reference not in ('passed','failed') or native not in ('passed','failed',None) or (native is None and reference!='passed'):
        raise ValueError('Unexpected incomplete raw outcome')
    return reference,native,skipped
def rows(directory, manifest, profile):
    stem,*sub=profile.split('/')
    path=directory/(stem+'.json')
    assert hashlib.sha256(path.read_bytes()).hexdigest()==manifest['receipts_sha256'][path.name], path.name
    data=read(path)
    if sub: data=data[sub[0]]
    out={}
    for c in data['cases']:
        key=(c.get('file'),c.get('line'),c.get('title',c.get('test')))
        assert key[-1] and key not in out, (profile,key)
        def status(row):return row['status'] if isinstance(row,dict) else None
        skipped=bool(c.get('platform_skipped'))
        if c.get('not_attempted') is not None:
            # Only these two pinned Linux-domain exclusions are represented by this transport.
            excluded={('security.test.ts',329):'upstream Windows-only guard',('unsafe-index-root.test.ts',55):'upstream body returns before assertions on Linux'}
            if profile=='p18-portal':
                assert key[0]=='portal-code-search.test.ts' and key[1] in (222,250,283,306,313,327,334) and c['not_attempted']=='deferred graph expansion or popularity backend' and c['rust'] is None
            else:
                assert profile=='p17-corpus' and key[:2] in excluded and c['not_attempted']==excluded[key[:2]]
                skipped=c['not_attempted']
        native=c.get('rust',c.get('port',c.get('native',c.get('default'))))
        # Phase24 explicitly attempted but excluded incompatible native
        # transport APIs, or retained reference-only cases. Compare the same
        # *attributed* domain, while preserving the original raw receipt.
        if profile=='p24-index' and isinstance(native,dict) and native.get('status')=='reference-only':
            assert c.get('native_exclusion') and c['native_exclusion']==native.get('reason')
            native=None
        if profile=='p24-store' and c.get('native_exclusion'):
            assert key[:2] in {('source-provider.test.ts',135),('source-provider.test.ts',150)}
            assert native['status']=='failed'
            native=None
        out[key]=validated(status(c.get('reference',c.get('original'))),status(native),skipped)
    return out
def compare(base, current):
    ms=[read(a/'manifest.json') for a in (base,current)]
    assert ms[0]['reference']==ms[1]['reference']
    old=read(base/'whole-parity-summary.json');new=read(current/'whole-parity-summary.json')
    profiles=list(old['individual_profiles']); assert set(profiles)<=new['individual_profiles'].keys()
    count=Counter(); gains=[];losses=[];ref_changes=[];uncredited=[]
    for p in profiles:
        a,b=[rows(d,m,p) for d,m in zip((base,current),ms)]
        if a.keys()!=b.keys(): raise ValueError(f'Original case identities changed in {p}')
        for k,r in a.items():
            n=b[k]; id={'profile':p,'file':k[0],'line':k[1],'case':k[2]}
            if (r[1] is None,r[2])!=(n[1] is None,n[2]):raise ValueError(('Changed measurement domain',id))
            if r[0]!=n[0]:ref_changes.append(dict(**id,previous=r[0],current=n[0]))
            if r[1] is None or r[2]:continue
            count['existing_executed_pairs']+=1
            count['previous_native_pass']+=r[1]=='passed';count['current_native_pass']+=n[1]=='passed'
            if (r[1]=='passed')!=(n[1]=='passed'):
                (gains if n[1]=='passed' else losses).append(dict(**id,previous=r[1],current=n[1]))
            if n[0]!='passed':uncredited.append(id)
    assert count['existing_executed_pairs']==old['counts']['paired_attempts'] and count['previous_native_pass']==old['counts']['native_raw_pass']
    return dict(reference=ms[0]['reference'],previous_product=ms[0]['product_commit'],current_product=ms[1]['product_commit'],counts=dict(count),gains=gains,losses=losses,reference_outcome_changes=ref_changes,overlap_cases_without_passing_current_original=uncredited,scope='Only the same unchanged original test identities in the previous paired profiles; excludes new profiles, not a proof of global nonregression.')
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('previous',type=Path);p.add_argument('current',type=Path);p.add_argument('--out',type=Path,required=True)
    a=p.parse_args();a.out.write_text(json.dumps(compare(a.previous,a.current),ensure_ascii=False,indent=2)+'\n')
