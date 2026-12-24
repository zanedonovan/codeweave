"""The fixed prior 17 literal bodies must remain unchanged, no new credit."""
import hashlib,importlib.util,json,sys
from pathlib import Path
H=Path(__file__).resolve().parent
S=importlib.util.spec_from_file_location('providers26',H.parent/'providers26/replay.py')
P=importlib.util.module_from_spec(S);S.loader.exec_module(P)
def sha(f):
 with open(f,'rb')as a:return hashlib.file_digest(a,'sha256').hexdigest()
def measure(up,cli,source,query,prior):
 # Unchanged actual native-body adapters and the original P26 historical comparison,
 # then rebind the same exact identities against terminal accepted .70.
 historical=P.measure(up,cli,source,query,H.parent/'quality/92cb6e3')
 old=json.loads(prior.read_text())
 def key(r):return(r['file'],r['line'],r['title'],r['expect_sites'])
 a={key(r):r for r in old['cases']};b={key(r):r for r in historical['cases']}
 assert a.keys()==b.keys() and len(a)==17 and old['source_sha256']==historical['source_sha256']
 assert old['native_pass']==14 and historical['native_pass']==14
 gains=[k for k in a if a[k]['rust']['status']!='passed'and b[k]['rust']['status']=='passed']
 losses=[k for k in a if a[k]['rust']['status']=='passed'and b[k]['rust']['status']!='passed']
 assert not gains and not losses,(gains,losses)
 historical.update(prior_pass=14,gains=[],losses=[],new_declaration_sites=0,
  accepted_previous_receipt_sha256=sha(prior),comparison_driver_sha256=sha(__file__),historical_body_driver_sha256=sha(H.parent/'providers26/replay.py'))
 return historical
if __name__=='__main__':
 up,cli,source,query,prior,out=map(lambda p:Path(p).resolve(),sys.argv[1:])
 m=measure(up,cli,source,query,prior);out.write_text(json.dumps(m,indent=2)+'\n');print({k:m[k]for k in ('prior_pass','native_pass','gains','losses')})
