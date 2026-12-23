"""Public compiler-backed source and archive controls. Artifacts distinguish real vs displaced."""
import hashlib,json,sqlite3,sys,subprocess,tempfile,shutil,os
from pathlib import Path
H=Path(__file__).resolve().parent
def sha(f):return hashlib.sha256(Path(f).read_bytes()).hexdigest()
def measure(old,new):
    fp=H/'fixture';a=H/'artifacts';compiler=json.loads((a/'compiler.json').read_text())
    for k,v in compiler['artifacts_sha256'].items():assert sha(a/k)==v
    for k,v in compiler['source_sha256'].items():assert sha(fp/k)==v
    o,n=map(sha,(old,new));results=[]
    def test(name,cond):
        if not cond: raise AssertionError(name)
        results.append(name)
    with tempfile.TemporaryDirectory()as d:
        d=Path(d);root=d/'project';shutil.copytree(fp,root);warm=d/'warm.db';fresh=d/'fresh.db'
        def cmd(exe,db,*args,ok=True):
            env={**os.environ}; 
            if exe==old:env['LLVM_PROFILE_FILE']=os.devnull
            p=subprocess.run([exe,'--repo','r','--db',db,*args],capture_output=True,env=env,timeout=60)
            if ok: assert p.returncode==0,p.stderr.decode()[:600];return json.loads(p.stdout)
            assert p.returncode!=0;return p.stderr.decode()
        def graph(db):
            with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
                return {t:c.execute('select '+fields+' from '+t+' order by '+fields).fetchall()for t,fields in [('repo','id,revision'),('node','id,name,path,start_line,end_line,scip'),('ref','src,kind,line,col,scip'),('edge','src,dst,kind,line,col,provenance')]}
        def targets(e,db,name):
            x=cmd(e,db,'callees',name);by={v['id']:v for v in x['nodes']};return {(by[v['to']['id']]['filePath'],by[v['to']['id']]['startLine'],by[v['to']['id']]['name'],v['kind'])for v in x['edges']if v['from']['id']==x['root']['id']and v['provenance']=='scip'}
        def index(e,db,op,artifact):return cmd(e,db,op,root,'--scip',a/artifact)
        i=index(old,warm,'index','altered.scip')
        test('real previous version accepted a purported declaration displaced to the recursive use',('store.ts',3,'read','calls') in targets(old,warm,'fromStore'))
        b=index(new,warm,'sync','altered.scip');test('same source and same altered artifact republished on upgrade',b['published'] and b['revision']!=i['revision']and not b['sourceChanges']['modified'])
        test('new same-source archive does not bind through displaced occurrence',not any(x[2]=='read'for x in targets(new,warm,'fromStore')))
        test('untouched other receiver survives independent of first',('store.ts',7,'read','calls') in targets(new,warm,'fromPeer'))
        index(new,fresh,'index','altered.scip');test('upgraded archive == fresh negative control',graph(warm)==graph(fresh))
        test('negative no-op',not index(new,warm,'sync','altered.scip')['published'])
        index(new,warm,'sync','compiler.scip')
        expected={'fromStore':('store.ts',3,'read','calls'),'fromPeer':('store.ts',7,'read','calls'),'accent':('store.ts',4,'café','calls'),'callArrow':('store.ts',10,'checksum','calls'),'readValue':('store.ts',7,'read','references'),'showsBadge':('component.tsx',1,'Badge','references')}
        for caller,endpoint in expected.items():test('real compiler endpoint '+caller,endpoint in targets(new,warm,caller))
        test('equal method spellings never cross receiver owners',('store.ts',7,'read','calls')not in targets(new,warm,'fromStore') and ('store.ts',3,'read','calls')not in targets(new,warm,'fromPeer'))
        test('JS method has actual compiler endpoint, distinct from call-role classification',('utility.js',1,'plain','calls') in targets(new,warm,'fromPlain'))
        ids={ (p,start):sym for _,name,p,start,_,sym in graph(warm)['node'] if name=='read' and p=='store.ts' }
        prefix='scip-typescript npm codeweave-scip19 1.0.0 `store.ts`/'
        test('full raw compiler identities remain exact even for same spelling',ids=={('store.ts',3):prefix+'Store#read().',('store.ts',7):prefix+'Peer#read().'})
        snap=graph(warm);corrupt=d/'invalid.scip';corrupt.write_bytes(b'\x0b')
        for _ in range(2):
            err=cmd(new,warm,'sync',root,'--scip',a/'compiler.scip','--scip',corrupt,ok=False)
            test('invalid corpus does not change archive and does not become a no-op on retry','invalid SCIP' in err and graph(warm)==snap)
        src=root/'store.ts';src.write_text('// moved one declaration line\n'+src.read_text())
        index(new,warm,'sync','moved.scip')
        test('regenerated real compiler source shift moves correct receiver edge once', {x for x in targets(new,warm,'fromStore')if x[2]=='read'}=={('store.ts',4,'read','calls')})
        fresh2=d/'moved-fresh.db';index(new,fresh2,'index','moved.scip')
        test('all identity/edge/ref/revision rows agree after source movement',graph(warm)==graph(fresh2))
        test('moved no-op',not index(new,warm,'sync','moved.scip')['published'])
        test('binary inputs unchanged',o==sha(old)and n==sha(new))
    return dict(previous_cli_sha256=o,current_cli_sha256=n,scip_producer_sha256=sha(a/'compiler.json'),scope='Producer-authentic named TS/JS/TSX checks plus separate intentionally displaced negative artifact; direct SDK facts, not editor, worker or runtime invocation guarantees.',checks=results,script_sha256=sha(__file__))
if __name__=='__main__':
    old,new,out=map(lambda x:Path(x).resolve(),sys.argv[1:]);r=measure(old,new);out.write_text(json.dumps(r,indent=2)+'\n');print(len(r['checks']))
