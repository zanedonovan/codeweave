"""One whole actual SCIP24 replay; fixed13 is a subset rejoin, not another run."""
import argparse,hashlib,json
from pathlib import Path
OLD='2ea033e9d17a5d733cea11bad7d124e22721903e86ff704aa9b0f8c2ff5df18c'
FIXED={'scip-adapter.test.ts':[240,257,275,287],'scip-sync.test.ts':[110,138,180,205,244,367],'scip-persistence.test.ts':[51],'scip-derived-bridges.test.ts':[134,143]}
def sha(p):
 with Path(p).open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def check(prior,current,out):
 assert sha(prior)==OLD
 old,new=[json.loads(p.read_bytes())for p in (prior,current)]
 key=lambda r:(r['file'],r['line'],r['title'])
 a,b=[{key(r):r for r in z['cases']}for z in (old,new)]
 assert len(a)==len(b)==24 and a.keys()==b.keys()
 for k in ('upstream','source_sha256','transport_sha256','reference_worker_sha256'):assert old[k]==new[k]
 selected=[k for k in a if k[1]in FIXED.get(k[0],[])]
 assert len(selected)==13 and sum(a[k]['expect_sites']for k in selected)==50 and sum(a[k]['expect_sites']for k in a)==79
 rows=[]
 for k in a:
  x,y=a[k],b[k];assert x['expect_sites']==y['expect_sites'] and x['reference']['status']==y['reference']['status']=='passed' and x['rust']['status']in ('passed','failed')and y['rust']['status']in ('passed','failed')
  rows.append(dict(file=k[0],line=k[1],title=k[2],expect_sites=x['expect_sites'],previous=x['rust']['status'],current=y['rust']['status'],fixed13=k in selected))
 def totals(rs):return dict(cases=len(rs),expects=sum(r['expect_sites']for r in rs),previous_pass=sum(r['previous']=='passed'for r in rs),current_pass=sum(r['current']=='passed'for r in rs),gains=sum(r['previous']=='failed'and r['current']=='passed'for r in rs),losses=sum(r['previous']=='passed'and r['current']=='failed'for r in rs))
 result={'upstream':new['upstream'],'native_cli_sha256':new['cli_sha256'],'native_sdk_sha256':new['sdk_sha256'],'previous_raw_sha256':sha(prior),'current_raw_sha256':sha(current),'driver_sha256':sha(__file__),'source_sha256':new['source_sha256'],'transport_sha256':new['transport_sha256'],'full24':totals(rows),'fixed13':totals([r for r in rows if r['fixed13']]),'rows':rows,'new_original_credit':0,'scope':'Same actual whole source invocations, fixed13 strictly selected from same native execution; not additional runtime rows.'}
 assert result['full24']==dict(cases=24,expects=79,previous_pass=13,current_pass=13,gains=0,losses=0) and result['fixed13']==dict(cases=13,expects=50,previous_pass=6,current_pass=6,gains=0,losses=0)
 out.write_text(json.dumps(result,indent=2)+'\n')
 print(result['full24'],result['fixed13'])
if __name__=='__main__':
 p=argparse.ArgumentParser();[p.add_argument(n,type=Path)for n in ('prior','current','out')];a=p.parse_args();check(**vars(a))
