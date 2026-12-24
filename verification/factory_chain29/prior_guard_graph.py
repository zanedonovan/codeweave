"""Observe unchanged existing Kotlin/Luau guard semantics on exact SDK proof bytes."""
import json,os,sqlite3,subprocess,sys,tempfile
from pathlib import Path
from compiler import sha,sh
from prior_guards import kotlin_cases,luau_cases
H=Path(__file__).resolve().parent
def measure(cli,proof,baseline=False):
 c=json.loads(proof.read_text());assert c['driver_sha256']==sha(H/'prior_guards.py');controls={(r['language'],r['case']):r for r in c['cases']};rows=[]
 with tempfile.TemporaryDirectory(prefix='factory29-prior-graph-')as tmp:
  w=Path(tmp);root=w/'src';root.mkdir();paths=set();db=w/'warm.db'
  def put(files):
   for p in paths-set(files):(root/p).unlink()
   paths.clear();paths.update(files)
   for p,s in files.items():f=root/p;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(s)
  def index(path,command):
   env={**os.environ,'NO_COLOR':'1','GIT_CONFIG_NOSYSTEM':'1'}
   if baseline:env['LLVM_PROFILE_FILE']=os.devnull
   p=subprocess.run([cli,'--db',path,'--repo','r','--json',command,root],env=env,cwd=w,capture_output=True,text=True,timeout=60);assert p.returncode==0,p.stderr
  def links(path,basis):
   con=sqlite3.connect(path.resolve().as_uri()+'?mode=ro',uri=True)
   try:
    data=[json.loads(r[0])for r in con.execute('SELECT data FROM file ORDER BY path')];ns={n['id']:n for f in data for n in f['nodes']};return sorted((ns[e['source']]['qualifiedName'],ns[e['target']]['qualifiedName'],e['kind'],e.get('line'),e.get('column'))for f in data for e in f['edges']if (e.get('metadata')or{}).get('basis')==basis)
   finally:con.close()
  cases=[('kotlin',n,files,ok,'kotlin-local-actual-typealias',2)for n,(files,_,ok)in kotlin_cases().items()]+[('luau',n,{'guard.luau':s},ok,'luau-local-numeric-prototype',1)for n,(s,ok)in luau_cases().items()]
  for i,(l,n,files,wanted,basis,count)in enumerate(cases):
   r=controls[(l,n)];assert r['graph_expected']==wanted and r['source_sha256']==({p:sh(s)for p,s in files.items()}if l=='kotlin'else sh(files['guard.luau']))
   put(files);index(db,'index'if i==0 else'sync');actual=links(db,basis);assert len(actual)==(count if wanted else 0),(l,n,actual)
   fresh=w/f'{i}.db';index(fresh,'index');assert links(fresh,basis)==actual
   rows.append(dict(language=l,case=n,actual=actual,warm_fresh_equal=True))
 return dict(cli_sha256=sha(cli),compiler_receipt_sha256=sha(proof),driver_sha256=sha(__file__),scope='Test-only previous bounded semantics; no new source credit.',cases=rows)
if __name__=='__main__':
 cli,proof,out=map(lambda p:Path(p).resolve(),sys.argv[1:4]);r=measure(cli,proof,'--baseline'in sys.argv[4:]);out.write_text(json.dumps(r,indent=2)+'\n');print(len(r['cases']),'actual existing guard graph cases')
