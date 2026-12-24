"""Sealed .73 genuine Kotlin compiler evidence vs one actual range-only
role1 movement. No candidate product source or build used by this driver."""
import hashlib,json,os,shutil,sqlite3,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
OLD='91dbbdd37234f2e037fae4c7ce2e65e732ece18f30310ad2830beb0e29266c16';SYMBOL='scip-java maven . . ledger/Wallet#pay().'

def sha(p):
 with Path(p).open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def main():
 old,b=map(lambda x:Path(x).resolve(),sys.argv[1:]);assert sha(old)==OLD
 r=json.loads((b/'compiler.json').read_text());assert r['source_commit']=='a609ba1adaf630292df5a73ec4ba06c170caba93'and r['producer_sha256']==sha(H/'produce.py')and r['decoder_source_sha256']==sha(H/'Artifacts.java') and sha(b/'compiler.scip')==r['actual_compiler_cases'][0]['artifact_sha256']
 assert r['compiler_abi']=='2.2.0'and all(x['rc']==0 for x in r['actual_compiler_runs'])and len(r['actual_documents'])==5
 for f,h in r['fixture_sha256'].items():assert sha(H/'fixture'/f)==h
 sdkroot=(b.parent if b.name=='corrected'else b)/'release-members'
 for f,v in r['authenticated_release_members'].items():assert sha(sdkroot/f)==v['sha256']
 for f,h in r['decoder_class_sha256'].items():assert sha(b/'decoder-classes'/f)==h
 java=Path('/usr/bin/java').resolve();assert sha(java)==r['jdk_java_sha256'];cp=os.pathsep.join(str(x)for x in [b/'decoder-classes',sdkroot/'scip-java-bindings-0.9.0.jar',sdkroot/'protobuf-java-4.34.2.jar'])
 artifact=b/'altered.scip';assert not artifact.exists()
 p=subprocess.run([java,'-cp',cp,'Artifacts','alter',b/'compiler.scip',artifact,H/'fixture',SYMBOL,'3','8','56'],capture_output=True,timeout=60,env={**os.environ,'LLVM_PROFILE_FILE':os.devnull});(b/'alter.log').write_bytes(p.stdout+p.stderr);assert p.returncode==0,p.stderr.decode(errors='replace');assert sha(artifact)!=sha(b/'compiler.scip')
 actual=p.stdout.decode().strip().split('\t');assert actual==['ALTER','ledger/Wallet.kt','0',SYMBOL,'[3, 8, 11]','[3, 56, 59]']
 result={'product_commit':'623ae8730a2dcb84f1ddbc54493f38e5df6bd28b','cli_sha256':sha(old),'compiler_receipt_sha256':sha(b/'compiler.json'),'driver_sha256':sha(__file__),'original_artifact_sha256':sha(b/'compiler.scip'),'altered_artifact_sha256':sha(artifact),'alter_decoder_log_sha256':sha(b/'alter.log'),'tampered':{'path':'ledger/Wallet.kt','symbol':SYMBOL,'definition_span':[3,8,11],'real_recursive_span':[3,56,59],'owner_role':1,'encoding':0,'all_other_decoded_fields_preserved':True},'actual_legacy':{},'scope':'Actual sealed .73 CLI and direct SQLite/public graph results. Genuine official compiler artifact separately retained; one role1 location-only counterfactual, no guessed producer. No new raw comparison credit.'}
 with tempfile.TemporaryDirectory(prefix='cw-kotlin31-old-',dir='/tmp')as tmp:
  t=Path(tmp);src=t/'project';shutil.copytree(H/'fixture',src)
  for label,name in [('genuine','compiler.scip'),('shifted','altered.scip')]:
   db=t/(label+'.db');env={**os.environ,'LLVM_PROFILE_FILE':os.devnull}
   def cmd(*args):
    p=subprocess.run([old,'--repo','r','--db',db,*args],capture_output=True,timeout=60,env=env);assert p.returncode==0,p.stderr.decode(errors='replace');return json.loads(p.stdout)
   index=cmd('index',src,'--scip',b/name)
   with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
    rows=c.execute('select id,path,name,kind,start_line,end_line,scip from node order by path,start_line,name,id').fetchall();assert len({x[0]for x in rows})==len(rows)
    pins=[dict(path=x[1],name=x[2],kind=x[3],line=x[4],end=x[5],symbol=x[6])for x in rows if x[6]is not None]
    all_nodes=[dict(path=x[1],name=x[2],kind=x[3],line=x[4],end=x[5])for x in rows]
    wallet=[x for x in rows if x[1]=='ledger/Wallet.kt'and x[2]=='pay'and x[4]==4];assert len(wallet)==1;pin=wallet[0][6]
    refs=c.execute('select kind,line,col,scip from ref where src=? order by line,col,kind',(wallet[0][0],)).fetchall()
   owners=['fromWallet','fromPeer','fromLabel','fromNew','fromTop','held','fields','indirect','unicode','ordinary'];relations={}
   for owner in owners:
    x=cmd('callees',owner);by={n['id']:n for n in x['nodes']};root=x['root']['id'];relations[owner]=sorted([(by[e['to']['id']]['filePath'],by[e['to']['id']]['name'],by[e['to']['id']]['kind'],by[e['to']['id']]['startLine'],e['kind'],e.get('line'),e.get('column'))for e in x['edges']if e['from']['id']==root and e['provenance']=='scip'])
   result['actual_legacy'][label]={'published':index.get('published'),'wallet_pay_pin':pin,'pins':pins,'nodes':all_nodes,'wallet_pay_raw_refs':refs,'public_scip_relations':relations}
   assert pin==SYMBOL and any(e[0]=='ledger/Wallet.kt'and e[1]=='pay'and e[3]==4 and e[4]=='calls'for e in relations['fromWallet']),('old actual expected false pin/public relation not observed',label,pin,relations['fromWallet'])
 result['actual_legacy_defect_reproduced']=True;(b/'baseline.json').write_text(json.dumps(result,indent=2)+'\n');print('Actual sealed .73 genuine and shifted definition both pinned Wallet pay, public call retained; separate role1 proof',sha(b/'baseline.json'),flush=True)
if __name__=='__main__':main()
