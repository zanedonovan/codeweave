"""Read-only planning audit; never used by product tests, candidate qualification or packaging."""
import argparse,hashlib,json,subprocess
from collections import Counter
from pathlib import Path
HERE=Path(__file__).resolve().parent
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
TOTAL={"provider-operation":(6,64),"mixed-provider-local":(46,313),"host-or-policy":(44,602),"local-primary":(131,1936)}
PROVIDERS=dict([("connection-profile",18),("engineer-setup",9),("omni-setup",14),("setup-wizard",11),("spanner-preflight",8),("terraform-template",4)])
CLASSIFICATIONS_SHA="aa454be8178941ae3de75b552883f09ef8f34980d19457280a7d40e9a5ee0a6f"
def sha(b):return hashlib.sha256(b).hexdigest()
def canonical(s):return json.dumps(s,sort_keys=True,ensure_ascii=False,separators=(',',':')).encode()
def need(x,msg):
    if not x:raise ValueError(msg)
def get(up):
    def git(*args):return subprocess.check_output(['git','-C',str(up),*args])
    need(git('rev-parse','HEAD').decode().strip()==PIN,"wrong original revision")
    subprocess.run(['git','-C',str(up),'diff','--quiet','HEAD','--','__tests__'],check=True)
    return json.loads(subprocess.check_output(['node',HERE.parent/'quality/test_declarations.cjs',up]))
def verify(up,ledger):
    data=json.loads(ledger.read_bytes());need(data['upstream']==PIN and data['release_effect']=='none' and data['executions_measured']==0,'scope is not execution evidence')
    sites=get(up);files=data['files'];need(set(sites)==set(files) and len(files)==227,'changed suite set')
    need(sha(canonical({k:[v['bucket'],v['reason']] for k,v in files.items()}))==CLASSIFICATIONS_SHA,'changed editorial classification or rationale')
    counts=Counter();n=Counter();outside={}
    for path,cases in sites.items():
        f=files[path];key=f['bucket'];name=Path(path).name.removesuffix('.test.ts')
        need(key in TOTAL and f['reason'].strip() and len(f['witnesses'])>0,'unclassified or ungrounded suite: '+path)
        blob=(up/path).read_bytes();need(sha(blob)==f['source_sha256'] and sha(canonical(cases))==f['decls_sha256'] and len(cases)==f['decls'],'source/decls changed: '+path)
        ref={c['line']:c for c in cases}
        for witness in f['witnesses']:
            row=ref.get(witness['line'])
            need(row is not None and row['title']==witness['decl'],'wrong source witness: '+path)
        counts[key]+=1;n[key]+=len(cases)
        if key=='provider-operation':outside[name]=len(cases)
    need(outside==PROVIDERS,'unreviewed vendor-only classification')
    need(sum(n.values())==2915 and {k:(counts[k],n[k]) for k in TOTAL}==TOTAL,'wrong denominator')
    return {'suites':sum(counts.values()),'declaration_sites':sum(n.values()),'buckets':{k:{'suites':counts[k],'sites':n[k]} for k in TOTAL},'release_effect':'none'}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('--ledger',type=Path,default=HERE/'ledger.json');a=p.parse_args()
    print(json.dumps(verify(a.upstream.resolve(),a.ledger),indent=2))
