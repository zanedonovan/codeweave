"""One fixed previous 70-body replay; the nine changed-profile cases remain fixed."""
import hashlib,importlib.util,json,sys
from pathlib import Path
H=Path(__file__).resolve().parent
S=importlib.util.spec_from_file_location('whole_resolution',H.parent/'resolution_bodies/run.py');P=importlib.util.module_from_spec(S);S.loader.exec_module(P)
SITES={3945:2,3967:1,3983:2,4000:1,4026:2,4043:1,4058:2,4076:1,4092:2}
def sha(p):
 with open(p,'rb')as f:return hashlib.file_digest(f,'sha256').hexdigest()
def measure(up,cli,prior):
 old=json.loads(prior.read_text());new=P.report(up,cli)
 def key(r):return(r['file'],r['line'],r['title'])
 a={key(r):r for r in old['cases']};b={key(r):r for r in new['cases']};assert a.keys()==b.keys()and len(a)==70 and old['source_sha256']==new['source_sha256']=='ed1ba17aa8a0cf147176d820688ee300528272cd55a160c23a030c818884ec99'
 fixed={k for k in a if k[1]in SITES};assert len(fixed)==9 and sum(SITES[k[1]]for k in fixed)==14
 def state(rows,k):return rows[k]['rust']['status']
 assert all(r['reference']['status']=='passed' for r in b.values()) and sum(state(a,k)=='passed'for k in fixed)==8
 gains=[k for k in a if state(a,k)!='passed'and state(b,k)=='passed'];losses=[k for k in a if state(a,k)=='passed'and state(b,k)!='passed'];assert not gains and not losses,(gains,losses)
 assert all(state(b,k)==('failed'if k[1]==4043 else'passed')for k in fixed)
 new['comparison']={'accepted_previous_sha256':sha(prior),'driver_sha256':sha(__file__),'new_declaration_sites':0,'gains':gains,'losses':losses,'fixed9':{'prior':8,'candidate':8,'static_expect_sites':14,'sites':[{'line':k[1],'title':k[2],'expect_sites':SITES[k[1]],'reference':b[k]['reference'],'rust':b[k]['rust']}for k in sorted(fixed)]},'prior70':old['native_passed'],'candidate70':new['native_passed']};return new
if __name__=='__main__':
 up,cli,prior,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(up,cli,prior);out.write_text(json.dumps(m,indent=2,ensure_ascii=False)+'\n');print({k:m['comparison'][k] for k in ('prior70','candidate70','gains','losses')})
