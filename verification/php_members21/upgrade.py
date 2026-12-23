"""One unchanged-source .62 -> .63 public graph migration. No source programme executes."""
import hashlib,json,os,subprocess,sys,tempfile
from pathlib import Path
def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def measure(old,new):
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w);src=tmp/'repo';src.mkdir();env=os.environ.copy();env.setdefault('LLVM_PROFILE_FILE',str(tmp/'%m-%p.profraw'))
        files={'src/API/Contract.php':'<?php namespace Lib; interface Contract {public function go();}',
                'src/Other/Contract.php':'<?php namespace Other; interface Contract {public function go();}',
                'src/App/User.php':'<?php\nnamespace App;\nuse Lib\\Contract as Bound;\nclass User {public function __construct(private readonly Bound $x){} public function run(){return $this->x->go();}}'}
        for name,val in files.items():
            f=src/name;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(val)
        def do(bin,db,*args):
            # Never mix prior instrumented product counters into the new object inventory.
            e={**env,'LLVM_PROFILE_FILE':os.devnull} if bin==old else env
            return json.loads(subprocess.check_output([bin,'--json','--db',db,'--repo','r',*args],env=e,text=True,timeout=60))
        def probe(bin,db):
            q=do(bin,db,'callees','run','--file','src/App/User.php')
            nodes={n['id']:n for n in [q['root'],*q['nodes']]}
            return [(nodes[e['to']['id']]['filePath'],nodes[e['to']['id']]['qualifiedName'],e['line'],e['column'],e.get('semantics')) for e in q['edges'] if e['kind']=='calls' and nodes[e['to']['id']]['name']=='go']
        db=tmp/'warm.db';cold=tmp/'fresh.db'
        a=do(old,db,'index',src);before=probe(old,db)
        assert before==[],before
        b=do(new,db,'sync',src);after=probe(new,db)
        c=do(new,cold,'index',src);fresh=probe(new,cold)
        d=do(new,db,'sync',src)
        assert a['published'] and b['published'] and c['published'] and not d['published']
        assert len({b['revision'],c['revision'],d['revision']})==1 and a['revision']!=b['revision']
        assert b['reused']==0 and b['extracted']==3 and d['extracted']==0 and d['reused']==3
        assert all(not b['sourceChanges'][k] for k in ('added','removed','modified')),b['sourceChanges']
        assert fresh==after==[('src/API/Contract.php','Lib::Contract::go',4,files['src/App/User.php'].splitlines()[3].index('$this'),'possible-virtual')],(fresh,after)
        return dict(previous_sha256=digest(old),candidate_sha256=digest(new),driver_sha256=digest(Path(__file__)),files={k:digest(src/k) for k in sorted(files)},oldEdges=before,migratedEdges=after,freshEdges=fresh,states=[{k:v[k] for k in ('revision','published','reused','extracted')} for v in (a,b,c,d)],unchangedSource=b['sourceChanges'])
if __name__=='__main__':
    old,new,out=map(lambda x:Path(x).resolve(),sys.argv[1:]);d=measure(old,new);out.write_text(json.dumps(d,indent=2)+'\n');print('unchanged .62 to .63 rederivation, fresh match, warm no-op')
