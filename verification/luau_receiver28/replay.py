"""One fixed receiver cohort for P28; separately identify Luau and R gains."""
import hashlib,importlib.util,json,sys
from pathlib import Path
H=Path(__file__).resolve().parent
S=importlib.util.spec_from_file_location('paired',H.parent/'local_es_calls/paired.py')
P=importlib.util.module_from_spec(S);S.loader.exec_module(P)
def sha(f):
 with open(f,'rb')as a:return hashlib.file_digest(a,'sha256').hexdigest()
def measure(up,cli,prior,expected):
 old=json.loads(prior.read_text());new=P.measure(up,cli)
 def key(r):return(r['file'],r['line'],r['title'],r.get('parameter_id'),json.dumps(r.get('parameter_origin'),sort_keys=True),r['expect_sites'])
 a={key(r):r for r in old['cases']};b={key(r):r for r in new['cases']}
 assert a.keys()==b.keys()and len(a)==32 and new['source_sha256']==old['source_sha256']
 assert all(r['reference']['status']=='passed'for r in b.values())
 fixed=[k for k in a if k[1]in(1970,1989,2074,2115)]
 assert len(fixed)==24 and sum(k[-1]for k in fixed)==78
 count=lambda rows,keys:sum(rows[k]['rust']['status']=='passed'for k in keys)
 assert count(a,a)==27 and count(a,fixed)==19
 gains=[k for k in a if a[k]['rust']['status']!='passed'and b[k]['rust']['status']=='passed']
 losses=[k for k in a if a[k]['rust']['status']=='passed'and b[k]['rust']['status']!='passed']
 target={"luau":(1970,"Luau (x = T.new(); x:log())"),"r":(1970,"R (x <- T$new(); x$log())")}
 assert not losses and {(k[1],k[3])for k in gains}=={target[x]for x in expected},(gains,losses,expected)
 new.update(new_declaration_sites=0,prior_receipt_sha256=sha(prior),driver_sha256=sha(__file__))
 new['comparison']={"fixed24":{"static_sites":4,"static_expect_sites":18,"expanded_expect_sites":78,"prior":19,"candidate":count(b,fixed)},"broader32":{"prior":27,"candidate":count(b,b)},"gains":[list(k)for k in gains],"losses":[list(k)for k in losses]}
 return new
if __name__=='__main__':
 up,cli,prior,out=map(lambda p:Path(p).resolve(),sys.argv[1:5]);selected=sys.argv[5:];assert selected and set(selected)<=set(("luau","r"))
 m=measure(up,cli,prior,selected);out.write_text(json.dumps(m,indent=2)+'\n');print(m['comparison'])
