"""Public CLI, two actual versions; non-UTF8 policy rejection cannot broaden a published graph."""
from pathlib import Path
import hashlib,json,os,sqlite3,subprocess,sys,tempfile
H=Path(__file__).resolve().parent
def sha(f):
    with open(f,'rb')as r:return hashlib.file_digest(r,'sha256').hexdigest()
def measure(old,new):
    with tempfile.TemporaryDirectory() as d:
        q=Path(d);p=q/'repo';p.mkdir();data=q/'graph.sqlite'
        for f,s in {'Models/CatalogBrand.cs':'namespace App.Models { public class CatalogBrand {} }','Entities/CatalogBrand.cs':'namespace App.Entities { public class CatalogBrand {} }','Pages/_Imports.razor':'@using App.Models\n','Pages/List.razor':'<h1>List</h1>\n@code {\n  private CatalogBrand _b = new CatalogBrand();\n}\n'}.items():
            f=p/f;f.parent.mkdir(exist_ok=True);f.write_text(s)
        def run(exe,db,args,expected=True):
            env={**os.environ,'HOME':str(q),'GIT_CONFIG_GLOBAL':os.devnull,'GIT_CONFIG_NOSYSTEM':'1'}
            if exe==old:env['LLVM_PROFILE_FILE']=os.devnull
            proc=subprocess.run([exe,'--repo','r','--db',db,'--json',*args],cwd=q,capture_output=True,env=env,timeout=40)
            if expected:assert proc.returncode==0,proc.stderr;return json.loads(proc.stdout)
            assert proc.returncode and b'invalid utf-8 sequence' in proc.stderr,proc.stderr
            return {'refused':'non-UTF8-policy','code':proc.returncode}
        def rev(db):
            with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)as c:return c.execute("select revision from repo where id='r'").fetchone()[0]
        def edges(db):
            with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as c:
                return list(c.execute("""select a.path,b.path,e.kind,e.line,e.col,e.provenance from edge e join node a on a.repo=e.repo and a.id=e.src join node b on b.repo=e.repo and b.id=e.dst where a.path='Pages/List.razor' and b.name='CatalogBrand' order by 1,2,3,4,5,6"""))
        def rows(folder):return [] if folder=='' else [('Pages/List.razor',folder+'/CatalogBrand.cs','references',3,10,'heuristic')]
        before=run(old,data,['index',p]);assert edges(data)==[]
        states=[]; imp=p/'Pages/_Imports.razor'
        def step(label,target):
            s=run(new,data,['sync',p]);e=edges(data);assert e==rows(target),(label,e)
            f=q/(label+'.sqlite');fresh=run(new,f,['index',p]);assert edges(f)==e and s['revision']==fresh['revision']
            if target:
                incoming=run(new,data,['callers','CatalogBrand','--file',target+'/CatalogBrand.cs'])
                outgoing=run(new,data,['callees','List','--file','Pages/List.razor'])
                assert all(any(e['kind']=='references' and e['line']==3 and e['column']==10 for e in w['edges']) for w in [incoming,outgoing])
            states.append(dict(case=label,revision=s['revision'],published=s['published'],extracted=s['extracted'],reused=s['reused'],edges=e))
        step('upgrade','Models');assert states[-1]['published']and before['revision']!=states[-1]['revision']
        step('repeat','Models');assert not states[-1]['published'] and states[-1]['reused']==4
        imp.write_text('@using App.Entities\n');step('retarget','Entities')
        imp.write_text('@using App.Entities\n@using App.Models\n');step('ambiguous','')
        imp.unlink();step('removed','')
        imp.write_text('@using App.Models\n');step('restored','Models')
        (p/'.gitignore').write_bytes(b'\x00\xff\xfe');failure=run(new,data,['sync',p],False);assert rev(data)==states[-1]['revision']and edges(data)==rows('Models')
        return dict(previous_sha256=sha(old),candidate_sha256=sha(new),driver_sha256=sha(Path(__file__)),old_revision=before['revision'],stages=states,unsafe_policy=failure,published_after_refusal=False)
if __name__=='__main__':
    old,new,out=map(lambda x:Path(x).resolve(),sys.argv[1:]);v=measure(old,new);out.write_text(json.dumps(v,indent=2)+'\n');print(len(v['stages']),'warm/fresh plus rollback')
