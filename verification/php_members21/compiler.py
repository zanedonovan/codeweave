"""Public CLI and PHP 8.4 checks on authored inert fixtures only; no target checkout execution."""
from pathlib import Path
import hashlib,io,json,os,sqlite3,subprocess,sys,tarfile,tempfile
PINNED={'php.deb':('111191e9eec53db65198f9a38a15dcbd498935be88e2fa83336ba142fd5ae152','usr/bin/php8.4'),'argon.deb':('a54a6640be69c29c1e43b14ee464484a6f20e33fe73200c02949cfeb03228547','usr/lib/x86_64-linux-gnu/libargon2.so.1')}
def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def run(*a,env=None,cwd=None):
    return subprocess.check_output(a,env=env,cwd=cwd,text=True,timeout=60)
def verified(php):
    for pkg,(h,name) in PINNED.items():
        assert digest(php/pkg)==h
        tar=subprocess.check_output(['dpkg-deb','--fsys-tarfile',php/pkg])
        with tarfile.open(fileobj=io.BytesIO(tar)) as f:assert hashlib.sha256(f.extractfile('./'+name).read()).hexdigest()==digest(php/'unpacked'/name)
    return php/'unpacked/usr/bin/php8.4',php/'unpacked/usr/lib/x86_64-linux-gnu'
def main(cli,dist):
    php,lib=verified(dist);rows=[]
    with tempfile.TemporaryDirectory() as d:
        temp=Path(d);project=temp/'project';project.mkdir();db=temp/'warm.db'
        env={**os.environ,'LC_ALL':'C'};env.setdefault('LLVM_PROFILE_FILE',str(temp/'%m-%p.profraw'))
        phpenv={**env,'LD_LIBRARY_PATH':str(lib)}
        cmd=lambda b,*xs:json.loads(run(cli,'--db',b,'--repo','r','--json',*xs,env=env))
        def put(r,s):
            f=project/r;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(s);return f
        def rep():
            return cmd(db,'sync' if db.exists() else 'index',project)
        def wanted_edges(b,f):
            g=cmd(b,'callees','run','--file',f);ns={n['id']:n for n in [g['root'],*g['nodes']]}
            edges=[]
            for e in g['edges']:
                q=ns[e['to']['id']]
                if e['kind']=='calls' and q['name']=='go':
                    rev=cmd(b,'callers',q['id'])
                    assert any(x['from']==e['from'] and x['to']==e['to'] and x.get('semantics')==e.get('semantics') for x in rev['edges'])
                    edges.append((q['filePath'],q['qualifiedName'],e.get('semantics'),e['line'],e['column']))
            return edges
        def check(label,filename,expected):
            r=rep()
            cold=temp/('cold-'+str(len(rows))+'.db');fresh=cmd(cold,'index',project)
            hits=wanted_edges(db,filename)
            assert fresh['revision']==r['revision'] and wanted_edges(cold,filename)==hits,(label,r,fresh,hits)
            assert hits==expected,(label,hits,expected)
            rows.append(dict(case=label,edges=hits,revision=r['revision'],reused=r['reused'],extracted=r['extracted'],freshEqualsWarm=True))
        user='src/App/User.php';target='src/API/Contract.php'
        iface='<?php namespace Lib; interface Contract {public function go();}'
        put(target,iface);put('src/Other/Contract.php',iface.replace('namespace Lib','namespace Other'))
        src='<?php\nnamespace App;\nuse Lib\\Contract as Bound;\nclass User {\n public function __construct(private readonly Bound $x) {}\n public function run(){return $this->x->go();}\n}\n'
        u=put(user,src);m=put('composer.json','{}')
        expected=[(target,'Lib::Contract::go','possible-virtual',6,src.splitlines()[5].index('$this'))]
        check('alias-promoted-declared-type-vs-actual-override',user,expected)
        pscript="""require $argv[1];require $argv[2];$p=new ReflectionProperty('App\\User','x');
        $impl=new class implements Lib\\Contract { public function go(){return 17;} };
        $r=new ReflectionMethod($p->getType()->getName(),'go');$m=new ReflectionMethod($impl,'go');
        echo json_encode([$p->getType()->getName(),$p->isPromoted(),$p->isReadOnly(),$r->getDeclaringClass()->getName(),$m->getDeclaringClass()->isAnonymous(),(new App\\User($impl))->run()]);"""
        observation=json.loads(run(php,'-n','-r',pscript,project/target,u,cwd=temp,env=phpenv))
        assert observation==['Lib\\Contract',True,True,'Lib\\Contract',True,17],observation
        rows[-1]['phpReflectionAndActualCall']=observation
        stamp=put('src/API/composer.json','{}');check('nested-manifest-only-change-retracts',user,[]);assert rows[-1]['extracted']==0
        stamp.unlink();check('nested-manifest-removed-restores',user,expected);assert rows[-1]['extracted']==0
        stamp.symlink_to(m);check('nonregular-marker-never-joins',user,[]);stamp.unlink()
        check('regular-outer-manifest-restored',user,expected)
        u.unlink();assigned=put('src/App/Holder.php','<?php\nnamespace App;\nuse Lib\\Contract as Bound;\nclass Holder {private $service; public function set(Bound $x){$this->service=$x;}\n public function run(){return $this->service->go();}}\n');p='src/App/Holder.php'
        check('sole-private-assignment-is-only-a-candidate',p,[(target,'Lib::Contract::go','possible-virtual',5,assigned.read_text().splitlines()[4].index('$this'))])
        v=json.loads(run(php,'-n','-r',"""require $argv[1];require $argv[2];$h=new App\\Holder();try{$h->run();$before='unexpected';}catch(Throwable $e){$before=get_class($e);}
           $h->set(new class implements Lib\\Contract {public function go(){return 23;}});echo json_encode([$before,$h->run(),(new ReflectionProperty($h,'service'))->hasType()]);""",project/target,assigned,cwd=temp,env=phpenv))
        assert v==['Error',23,False],v;rows[-1]['phpBeforeAfterSetterAndDeclaredPropertyType']=v
        def file_imports(b,r,goal):
            with sqlite3.connect(f'file:{b}?mode=ro',uri=True) as conn:
                return conn.execute('select e.line,e.col from edge e join node n on n.repo=e.repo and n.id=e.src join node t on t.repo=e.repo and t.id=e.dst where n.repo=? and n.path=? and t.path=? and t.kind=? and e.kind=?',('r',r,goal,'file','imports')).fetchall()
        alternate=temp/'search';alternate.mkdir()
        for rel in ['lib.php','inc/db.php']:
            goal='src/'+rel;file=put(goal,'<?php return 17;');alt=alternate/rel;alt.parent.mkdir(exist_ok=True);alt.write_text('<?php return 8;')
            for anchored,expect in [(False,[17,8]),(True,[17,17])]:
                expr="__DIR__ . '/"+rel+"'" if anchored else "'"+rel+"'"
                page=put('src/page.php',f"<?php\nrequire {expr};\n")
                # PHP includes in a standalone statement discard the included return value.
                # Compare two distinct harmless deterministic file effects instead.
                file.write_text("<?php $GLOBALS['proof']=17;");alt.write_text("<?php $GLOBALS['proof']=8;")
                values=[int(run(php,'-n','-d','include_path='+str(root),'-r',"""require $argv[1];echo $GLOBALS['proof'];""",page,env=phpenv,cwd=temp)) for root in [project/'src',alternate]]
                assert values==expect,(rel,anchored,values)
                r=rep();cold=temp/('inc'+str(len(rows))+'.db');assert r['revision']==cmd(cold,'index',project)['revision']
                hits=file_imports(db,'src/page.php',goal)
                assert hits==file_imports(cold,'src/page.php',goal)==([(2,0)] if anchored else []),(rel,anchored,hits)
                rows.append(dict(case=('anchored-' if anchored else 'ambient-')+rel,phpResultsUnderTwoSearchPaths=values,fileImports=hits,source_sha256=digest(page),freshEqualsWarm=True))
        return dict(implementation='authored local PHP fixtures only; no Composer/autoloader execution',runtime=run(php,'-n','-v',env=phpenv).splitlines()[0],php_sha256=digest(php),binary_sha256=digest(cli),driver_sha256=digest(Path(__file__)),cases=rows)
if __name__=='__main__':
    cli,php,out=map(lambda s:Path(s).resolve(),sys.argv[1:]);d=main(cli,php);out.write_text(json.dumps(d,indent=2)+'\n');print(len(d['cases']),'real PHP8.4 or cold/warm CLI controls')
