#!/usr/bin/env python3
"""One fixed receiver cohort: compare actual current raw body replay with sealed .71.
Reuse an existing actual invocation receipt when the full independent lane ran it.
"""
import argparse,importlib.util,json
from pathlib import Path
from fixtures import sha,SOURCE_SHA,PIN
HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[1]
PRIOR_SHA='2ac47430e6021485aa564fa061c4cbaf851242ea3015cd86d7a7f7146d928e38'
S=importlib.util.spec_from_file_location('paired',HERE.parent/'local_es_calls/paired.py')
P=importlib.util.module_from_spec(S);S.loader.exec_module(P)
def key(r):
    return(r['file'],r['line'],r['title'],r.get('parameter_id'),json.dumps(r.get('parameter_origin'),sort_keys=True),r['expect_sites'])
def compare(up,cli,prior,current):
    assert sha(prior)==PRIOR_SHA
    old=json.loads(prior.read_text());new=json.loads(current.read_text())
    assert old['source_sha256']==new['source_sha256']==SOURCE_SHA and old['upstream']==new['upstream']==PIN
    assert new['binary_sha256']==sha(cli) and new['sources']==old['sources']
    assert sha(Path(up)/'__tests__/resolution.test.ts')==SOURCE_SHA
    for path,digest in new['sources'].items():assert sha(ROOT/path)==digest
    a={key(r):r for r in old['cases']};b={key(r):r for r in new['cases']}
    assert len(a)==len(b)==len(old['cases'])==len(new['cases'])==32 and a.keys()==b.keys();assert all(a[k]['reference']==b[k]['reference'] and b[k]['reference']['status']=='passed' for k in a)
    fixed=[k for k in a if k[1]in(1970,1989,2074,2115)];assert len(fixed)==24 and sum(k[-1]for k in fixed)==78
    count=lambda rows,keys:sum(rows[k]['rust']['status']=='passed'for k in keys)
    assert count(a,a)==29 and count(a,fixed)==21
    gains=[k for k in a if a[k]['rust']['status']!='passed'and b[k]['rust']['status']=='passed'];losses=[k for k in a if a[k]['rust']['status']=='passed'and b[k]['rust']['status']!='passed']
    target=[k for k in a if k[1]==1970 and k[3]=='Swift (let x = T())' and json.loads(k[4])==dict(binding='cases',index=6,line=1945) and k[-1]==2]
    assert len(target)==1 and gains==target and not losses,(gains,losses)
    retained=[k for k in a if k[1]==1970 and ((k[3]=='Luau (x = T.new(); x:log())' and json.loads(k[4])==dict(binding='cases',index=14,line=1961)) or (k[3]=='R (x <- T$new(); x$log())' and json.loads(k[4])==dict(binding='cases',index=15,line=1963)))];assert len(retained)==2 and all(a[k]['rust']['status']==b[k]['rust']['status']=='passed'for k in retained)
    assert {k[3]for k in b if b[k]['rust']['status']!='passed'}=={'C# (var x = new T)','Luau'}
    new.update(new_declaration_sites=0,prior_receipt_sha256=sha(prior),current_raw_receipt_sha256=sha(current),driver_sha256=sha(Path(__file__)))
    new['comparison']={'fixed24':{'static_sites':4,'static_expect_sites':18,'expanded_expect_sites':78,'prior':21,'candidate':count(b,fixed)},'broader32':{'prior':29,'candidate':count(b,b)},'gains':[list(k)for k in gains],'losses':[list(k)for k in losses],'p28_gains_retained':[list(k)for k in retained]}
    return new
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__)
    for k in ('upstream','cli','prior','output'):a.add_argument(k,type=Path)
    x=a.add_mutually_exclusive_group(required=True);x.add_argument('--current-raw',type=Path);x.add_argument('--raw-output',type=Path)
    p=a.parse_args();up=p.upstream.resolve();cli=p.cli.resolve();prior=p.prior.resolve();current=p.current_raw or p.raw_output
    if p.raw_output:
        raw=P.measure(up,cli);current.write_text(json.dumps(raw,indent=2,ensure_ascii=False)+'\n')
    result=compare(up,cli,prior,current.resolve());p.output.write_text(json.dumps(result,indent=2,ensure_ascii=False)+'\n');print(result['comparison'])
