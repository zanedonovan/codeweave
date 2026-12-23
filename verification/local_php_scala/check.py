"""Real, signed PHP and two Scala compilers; check the same source with public SQLite CLI/SDK."""
import argparse, hashlib, io, json, os, re, subprocess, tarfile, tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
PACKAGES={"php.deb":("111191e9eec53db65198f9a38a15dcbd498935be88e2fa83336ba142fd5ae152","usr/bin/php8.4"),
          "argon.deb":("a54a6640be69c29c1e43b14ee464484a6f20e33fe73200c02949cfeb03228547","usr/lib/x86_64-linux-gnu/libargon2.so.1")}
def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def run(*cmd,env=None,cwd=None,input=None):return subprocess.check_output(cmd,cwd=cwd,env=env,input=input,text=True,timeout=100)
def tools(php,jars):
    for package,(expected,name) in PACKAGES.items():
        assert digest(php/package)==expected
        with tarfile.open(fileobj=io.BytesIO(subprocess.check_output(['dpkg-deb','--fsys-tarfile',php/package]))) as archive:
            assert hashlib.sha256(archive.extractfile('./'+name).read()).hexdigest()==digest(php/'unpacked'/name)
    spec=H.parent/'scala_php_factory'/'compiler-jars.json'; opts=json.loads(spec.read_text())
    for item in opts:assert digest(jars/item['file'])==item['sha256']
    return php/'unpacked/usr/bin/php8.4',php/'unpacked/usr/lib/x86_64-linux-gnu',opts
def graph(cli,probe,db,project,path,src,expected,qualifier='possible-virtual'):
    f=project/path;f.write_text(src)
    def command(db,*args):return json.loads(run(cli,'--db',db,'--repo','r','--json',*args))
    report=command(db,'sync' if db.exists() else 'index',project)
    def edges(db,func):
        g=command(db,'callees',func,'--file',path);base=g['root']['id']
        nodes={n['id']:n for n in [g['root'],*g['nodes']]}
        sid=lambda target:nodes[target]['filePath']+':'+nodes[target]['qualifiedName']
        results=[]
        for e in g['edges']:
            if e['kind']!='calls' or nodes[e['to']['id']]['kind']!='method':continue
            t=e['to']['id'];results.append((sid(t),e.get('semantics'),e['line'],e['column']))
            rev=command(db,'callers',t)
            assert any(q['from']==e['from'] and q['to']==e['to'] and q.get('semantics')==e.get('semantics') for q in rev['edges'])
        w=json.loads(run(probe,'callGraph',db,'r',input=json.dumps({'id':base,'depth':1})))
        assert w['revision']==g['revision']
        edge_set={(sid(o['target']),o.get('semantics'),o['line'],o['column']) for o in w['result']['edges'] if o['kind']=='calls' and o['source']==base and nodes[o['target']]['kind']=='method'}
        assert set(results)==edge_set
        return sorted(results)
    with tempfile.TemporaryDirectory() as test:
        cold=Path(test)/'fresh.db';fresh=command(cold,'index',project)
        assert fresh['revision']==report['revision']
        out={}
        for name,value in expected.items():
            a=edges(db,name);assert a==edges(cold,name)
            assert [(e[0],e[1]) for e in a]==([(path+':'+value,qualifier)] if value else []),(name,value,a,src)
            out[name]=a
        return out
def measure(up,php,jars,cli,probe):
    exe,lib,opts=tools(php,jars);raw=run('git','-C',up,'show',PIN+':__tests__/resolution.test.ts')
    fx=json.loads(run('node',H/'fixtures.cjs',up,input=raw));rows=[]
    with tempfile.TemporaryDirectory() as td:
        w=Path(td);env={**os.environ,'LD_LIBRARY_PATH':str(lib),'LC_ALL':'C'};env.setdefault('LLVM_PROFILE_FILE',str(w/'%p.profraw'))
        a=fx['PHP ($x = new T)']['src'];b=fx['PHP (f(T $x))']['src'];pr=w/'php';pr.mkdir();db=w/'php.db'
        reflect="""require $argv[1];$fn=new ReflectionFunction($argv[2]);$ps=$fn->getParameters();
$arg=$ps?new ($argv[3]):null;$m=new ReflectionMethod($argv[3],'log');
try{$value=$ps?$fn->invoke($arg):$fn->invoke();}catch(Throwable $x){$value=get_class($x);}
echo json_encode([$ps?(string)$ps[0]->getType():null,$m->getDeclaringClass()->getName(),$m->isPublic(),$m->getStartLine(),$value]);"""
        for label,s,cases in [
            ('php-new',a,[('useIt','Logger',None,1,'Logger::log')]),
            ('php-formals',b,[('useIt','Logger','Logger',1,'Logger::log'),('useOther','Other','Other',2,'Other::log')]),
            ('php-private',a.replace('function log','private function log'),[('useIt','Logger',None,'Error',None)]),
            ('php-rebound',b.replace('return $lg->log();','$lg=new Other(); return $lg->log();'),[('useIt','Logger','Logger',2,None),('useOther','Other','Other',2,'Other::log')]),
            ('php-namespace-alias',a.replace('class Logger','use Logger as T;\nclass Logger').replace('new Logger()','new T()'),[('useIt','Logger',None,1,None)]),
            ('php-subclass',b+'class Sub extends Logger { function log(){return 9;} }\n',[('useIt','Sub','Logger',9,'Logger::log')]),
            ('php-restored',a,[('useIt','Logger',None,1,'Logger::log')])]:
            path=pr/'svc.php';path.write_text(s);assert 'No syntax errors' in run(exe,'-n','-l',path,env=env)
            native=graph(cli,probe,db,pr,path.name,s,{k:q for k,_,_,_,q in cases});seen={}
            for name,ty,expected_type,val,_ in cases:
                obs=json.loads(run(exe,'-n','-r',reflect,path,name,ty,env=env))
                assert (obs[0],obs[1],obs[2],obs[4])==(expected_type,ty,label!='php-private',val),(label,obs)
                seen[name]=dict(formal=obs[0],actual_decl=obs[1],public=obs[2],method_line=obs[3],result=obs[4])
            rows.append(dict(case=label,source=hashlib.sha256(s.encode()).hexdigest(),native=native,observations=seen))
        base=fx['Scala (val x = new T)']['src'];pr=w/'scala';pr.mkdir();db=w/'scala.db'
        (pr/'Decoy.scala').write_text('package outside\nclass Logger {def log():Int = 4}\n')
        for label,s,wanted,observed in [
            ('scala-new',base,'Logger::log','Logger.log:()I'),
            ('scala-private',base.replace('def log()','private def log()'),None,'private'),
            ('scala-retarget',base.replace('class Logger','class Other').replace('new Logger','new Other'),'Other::log','Other.log:()I'),
            ('scala-mutable-binding',base.replace('val lg','var lg'),None,'Logger.log:()I'),
            ('scala-restored',base,'Logger::log','Logger.log:()I')]:
            path=pr/'Svc.scala';path.write_text(s); native=graph(cli,probe,db,pr,path.name,s,{'use':wanted});obs={}
            for v,compiler in [('2.13.16','scala.tools.nsc.Main'),('3.3.8','dotty.tools.dotc.Main')]:
                cp=os.pathsep.join(str(jars/x['file']) for x in opts if x['file'].endswith('-2.13.16.jar')==v.startswith('2.'))
                with tempfile.TemporaryDirectory(dir=w) as out:
                    cmd=['java','-Xmx320m','-Duser.home='+str(w),'-cp',cp,compiler,'-classpath',cp,'-d',out,path,pr/'Decoy.scala']
                    p=subprocess.run(cmd,capture_output=True,text=True,env=env,timeout=60)
                    if label=='scala-private':
                        msg=re.sub(r'\x1b\[[0-9;]*m','',(p.stderr+p.stdout)).lower()
                        assert p.returncode!=0 and 'log' in msg and ('private' in msg or 'cannot be accessed' in msg),(label,v,p.stderr);obs[v]='private access';continue
                    assert p.returncode==0,(v,p.stderr)
                    j=run('java','-m','jdk.jdeps/com.sun.tools.javap.Main','-classpath',out,'-c','A$',env=env)
                    assert re.findall(r'invokevirtual\s+#\d+\s+// Method ([\w/]+\.log:\(\)I)',j)==[observed],(label,v,j)
                    obs[v]=observed
            rows.append(dict(case=label,source=hashlib.sha256(s.encode()).hexdigest(),native=native,compiler=obs))
    return dict(upstream=PIN,resolution_test_sha256=hashlib.sha256(raw.encode()).hexdigest(),origins={k:v['origin'] for k,v in fx.items()},compiler_versions={'php':run(exe,'-n','-v',env=env).splitlines()[0],'scala':['2.13.16','3.3.8']},tools=dict(native_sha256=digest(cli),sdk_probe_sha256=digest(probe),driver_sha256=digest(Path(__file__)),fixtures_sha256=digest(H/'fixtures.cjs')),counts={'authored_or_replayed_fixtures':len(rows),'new_upstream_declarations':0},cases=rows)
if __name__=='__main__':
    p=argparse.ArgumentParser()
    for k in ('upstream','php','jars','cli','sdk_probe','output'):p.add_argument(k,type=Path)
    a=p.parse_args();d=measure(*[getattr(a,k).resolve() for k in ('upstream','php','jars','cli','sdk_probe')]);a.output.write_text(json.dumps(d,indent=2)+'\n');print(len(d['cases']),'native CLI+SDK and independent language cases')
