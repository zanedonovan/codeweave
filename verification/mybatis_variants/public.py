"""Public impact paths and persisted source conditions, no database connections to application data."""
import hashlib,json,os,sqlite3,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
def sha(p):
    with open(p,'rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
READ="""<mapper namespace="demo.Read">
<select id="pg" databaseId="pg"><include refid="demo.Ops.cols"/></select>
<select id="mysql" databaseId="mysql"><include refid="demo.Ops.cols"/></select>
<select id="any"><include refid="demo.Ops.cols"/></select>
<select id="wrong" databaseId="mysql"><include refid="demo.Ops.onlyPg"/></select>
<select id="dynamic" databaseId="${db}"><include refid="demo.Ops.cols"/></select>
</mapper>
"""
DEFS="""<mapper namespace="demo.Ops">
<sql id="cols">DEFAULT_SENTINEL</sql>
<sql id="cols" databaseId="pg">PG_SENTINEL</sql>
<sql id="onlyPg" databaseId="pg">ONLY_PG_SENTINEL</sql>
</mapper>
"""
def field(k,b):
    def var(n):return bytes([n]) if n<128 else bytes([128+n%128])+var(n//128)
    return var(8*k+2)+var(len(b))+b
def measure(old,new,stage=False):
    with tempfile.TemporaryDirectory() as d:
        w=Path(d); src=w/'src'; src.mkdir(); (src/'pom.xml').write_text('<project/>')
        def write(p,s): f=src/p; f.parent.mkdir(exist_ok=True,parents=True); f.write_text(s)
        write('read.xml',READ);write('defs.xml',DEFS)
        def cmd(exe,db,*args):
            env=dict(os.environ)
            if exe==old:env['LLVM_PROFILE_FILE']='/dev/null'
            return json.loads(subprocess.check_output([exe,'--repo','r','--json','--db',db,*args],env=env,timeout=60))
        def witness(exe,db):
            with sqlite3.connect(db.as_uri()+'?mode=ro',uri=True)as cx:
                rows={i:(n,p,l)for i,n,p,l in cx.execute("select id,name,path,start_line from node where repo='r' and kind='method'")}
                direct={}; ids={str((n,p,l)):i for i,(n,p,l) in rows.items()}
                for target,(n,path,line) in rows.items():
                    if path!='defs.xml':continue
                    outer=cmd(exe,db,'impact',target,'--depth','1');assert not outer['truncated'] and outer['root']['id']==target
                    reached={e['from']['id'] for e in outer['edges'] if e['to']['id']==target and e['kind']=='references'}
                    stored={a:json.loads(data) for a,data in cx.execute("""select json_extract(j.value,'$.source'),j.value
                        from file f,json_each(f.data,'$.edges') j where f.repo='r' and f.path='read.xml'
                        and json_extract(j.value,'$.kind')='references' and json_extract(j.value,'$.target')=?""",[target])}
                    assert {a for a in reached if rows.get(a,('',''))[1]=='read.xml'}==set(stored)
                    for a,edge in stored.items():
                        assert edge['metadata']['basis']=='mybatis:include' and edge['metadata']['runtimeVerified'] is False
                        key=rows[a][0];assert key not in direct
                        direct[key]=dict(target_name=n,target_line=line,source=a,target=target,edge=edge)
                scalar=cx.execute("select count(*) from file f where repo='r' and (instr(data,'DEFAULT_SENTINEL') or instr(data,'PG_SENTINEL'))").fetchone()[0]
                assert scalar==0
                return dict(rows=direct,ids=ids)
        sig=lambda rows:{k:v['target_line'] for k,v in rows['rows'].items()}
        warm=w/'warm.db';fresh=w/'fresh.db'
        a=cmd(old,warm,'index',src);before=witness(old,warm);assert sig(before)=={'wrong':4},sig(before)
        update=cmd(new,warm,'sync',src); cold=cmd(new,fresh,'index',src)
        after=witness(new,warm); independent=witness(new,fresh)
        want={'pg':3,'mysql':2}
        if not stage:
            assert update['published'] and update['extracted']==3 and update['revision']==cold['revision']
            assert after==independent
        assert sig(independent)==want and before['ids']==independent['ids'],(sig(independent),want)
        repeat=cmd(new,fresh,'sync',src);assert not repeat['published'] and repeat['extracted']==0
        observed={}
        def check(name,want,args=(),removed=False):
            u=cmd(new,fresh,'sync',src,*args,*(('--no-scip-guard',)if removed else ()))
            j=w/(name+'.db');f=cmd(new,j,'index',src,*args);assert u['revision']==f['revision']
            x=witness(new,fresh);assert x==witness(new,j) and sig(x)==want,(name,sig(x),want)
            observed[name]=dict(rows=sig(x),revision=u['revision'])
        write('defs.xml',DEFS.replace('databaseId="pg">PG_SENTINEL','databaseId="mysql">PG_SENTINEL'))
        check('retarget',{'mysql':3,'pg':2})
        write('defs.xml',DEFS.replace('<sql id="cols" databaseId="pg">PG_SENTINEL</sql>',''))
        check('fallback',{'pg':2,'mysql':2,'any':2})
        (src/'defs.xml').unlink();check('delete',{})
        write('defs.xml',DEFS);check('readd',want)
        write('competitor.xml','<mapper namespace="demo.Ops"><sql id="cols" databaseId="pg"/></mapper>')
        check('duplicate',{})
        (src/'competitor.xml').unlink();write('other/pom.xml','<project/>');write('other/x.xml',DEFS);check('scope',want)
        def overlay(p): (w/'x.scip').write_bytes(field(2,field(1,p.encode())+field(5,(src/p).read_bytes())+bytes([48,1])))
        write('competitor.xml','<mapper namespace="demo.Ops"><sql id="cols" databaseId="pg"/></mapper>')
        overlay('competitor.xml');check('covered_duplicate',{},('--scip',w/'x.scip'))
        (src/'competitor.xml').unlink();check('covered_duplicate_removed',want,removed=True)
        for p in ['read.xml','defs.xml']:
            overlay(p);check('compiler_owns_'+p,{},('--scip',w/'x.scip'))
            check('overlay_removed_'+p,want,removed=True)
        return dict(previous_sha256=sha(old),candidate_sha256=sha(new),transport_sha256=sha(__file__),fixture_sha256={k:hashlib.sha256(v.encode()).hexdigest()for k,v in {'read.xml':READ,'defs.xml':DEFS}.items()},stage=stage,epochs=[{k:x[k]for k in('revision','extracted','reused','published')}for x in(a,update,cold,repeat)],previous=before,upgraded=after,fresh=independent,controls=observed,scope='Actual CLI impact with SQLite metadata; conditional static source includes only, application database never queried. Compiler-authority tests use synthetic documents.')
if __name__=='__main__':
    old,new,out=map(lambda a:Path(a).resolve(),sys.argv[1:4]);v=measure(old,new,'--stage' in sys.argv[4:]);out.write_text(json.dumps(v,indent=2)+'\n');print(v['epochs'],list(v['controls']))
