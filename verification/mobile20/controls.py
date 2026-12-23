"""Public compiler-backed import transfer. No release, service, network or hypothetical calls."""
import hashlib,json,os,shutil,sqlite3,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
def sha(f):
    with open(f,'rb')as a:return hashlib.file_digest(a,'sha256').hexdigest()
def measure(old,new):
    fp=H.parent/'scip19/fixture';a=H.parent/'scip19/artifacts';docs=json.loads((a/'compiler.json').read_text())
    for k,v in docs['source_sha256'].items():assert sha(fp/k)==v
    for k,v in docs['artifacts_sha256'].items():assert sha(a/k)==v
    h=(sha(old),sha(new));checks=[]
    def test(name,ok):
        if not ok:raise AssertionError(name)
        checks.append(name)
    with tempfile.TemporaryDirectory()as tmp:
        tmp=Path(tmp);root=tmp/'repo';shutil.copytree(fp,root);db=tmp/'warm.db'
        def cmd(exe,db,op):
            env={**os.environ,'LLVM_PROFILE_FILE':os.devnull}if exe==old else os.environ
            return json.loads(subprocess.check_output([exe,'--repo','r','--db',db,op,root,'--scip',a/'compiler.scip'],env=env))
        def state(archive):
            with sqlite3.connect(f'file:{archive}?mode=ro',uri=True)as c:
                edges=c.execute("""select src.path,dst.path,e.kind,e.line,e.col,e.provenance from edge e join node src on e.repo=src.repo and e.src=src.id join node dst on e.repo=dst.repo and e.dst=dst.id where src.kind='file' and dst.kind='file' order by 1,2,3,4,5,6""").fetchall()
                pins=c.execute("select id,scip from node where scip is not null order by id").fetchall()
                refs=c.execute("select src,kind,line,col,scip from ref where scip is not null order by 1,2,3,4,5").fetchall()
                return edges,pins,refs
        # SCIP references live in ref; public navigation joins them to definitions at query time.
        def resolved(exe,archive):
            def query(name):
                env={**os.environ,'LLVM_PROFILE_FILE':os.devnull}if exe==old else os.environ
                q=json.loads(subprocess.check_output([exe,'--repo','r','--db',archive,'callees',name],env=env))
                nodes={n['id']:n for n in q['nodes']}
                return sorted((e['from']['id'],e['to']['id'],nodes[e['to']['id']]['filePath'],nodes[e['to']['id']]['startLine'],nodes[e['to']['id']]['name'],e['kind'],e.get('line'),e.get('column'),e['provenance']) for e in q['edges'] if e['from']['id']==q['root']['id'] and e['provenance']=='scip')
            return {k:query(k)for k in ('fromStore','fromPeer','accent','callArrow','readValue','showsBadge','fromPlain')}
        def imports(x):
            return [r for r in x[0]if r[0]=='use.ts'and r[2]=='imports']
        oldstate=cmd(old,db,'index');prev=state(db);previous_resolved=resolved(old,db)
        test('previous .61 omitted actual static use.ts import',not imports(prev))
        upgraded=cmd(new,db,'sync');current=state(db)
        test('identical source + corpus triggers actual product migration',upgraded['published']and upgraded['revision']!=oldstate['revision']and not upgraded['sourceChanges']['modified'])
        col=(fp/'use.ts').read_text().splitlines()[0].index('./store.js')
        test('one source import at literal coordinates to the real compiler-selected TS file',imports(current)==[('use.ts','store.ts','imports',1,col,'syntax')])
        test('full raw compiler identities and complete compiler reference site multiset unchanged',bool(prev[1])and bool(prev[2])and prev[1:]==current[1:])
        witness=resolved(new,db)
        test('seven public callee queries retain actual compiler-resolved source edges',all(previous_resolved.values())and witness==previous_resolved)
        test('same-spelled methods still resolve to their own receiver',all({(r[2],r[3])for r in witness[k]if r[4:6]==('read','calls')}=={('store.ts',line)}for k,line in [('fromStore',3),('fromPeer',7)]))
        fresh=tmp/'fresh.db';cmd(new,fresh,'index');test('new warm equals independently fresh',current==state(fresh)and witness==resolved(new,fresh))
        test('ordinary unchanged no-op',not cmd(new,db,'sync')['published'])
        (root/'store.js').write_text('export const competing=true;\n')
        cmd(new,db,'sync');collided=state(db)
        test('different indexed candidate suppresses guessed target without losing real compiler edges',not imports(collided)and collided[1:]==prev[1:]and witness==resolved(new,db))
        fresh2=tmp/'second.db';cmd(new,fresh2,'index');test('ambiguous changed repository equals fresh',collided==state(fresh2))
        (root/'store.js').unlink();cmd(new,db,'sync');test('removing ambiguous source retains exactly one dependency',current==state(db))
        (root/'store.ts').unlink();cmd(new,db,'sync');test('genuinely missing file retracts dependency',not imports(state(db)))
    assert h==(sha(old),sha(new))
    return dict(previous_cli_sha256=h[0],current_cli_sha256=h[1],scip_producer_sha256=sha(a/'compiler.json'),script_sha256=sha(__file__),checks=checks,scope='Actual same project, same compiler artifact, changed product; tested local import ownership, not deployed or executed JS.')
if __name__=='__main__':
    old,new,out=map(lambda x:Path(x).resolve(),sys.argv[1:]);o=measure(old,new);out.write_text(json.dumps(o,indent=2)+'\n');print(len(o['checks']))
