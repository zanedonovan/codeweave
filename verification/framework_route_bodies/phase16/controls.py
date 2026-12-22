#!/usr/bin/env python3
"""Run genuine Java and Go program controls next to (never through) the CLI. No server."""
import argparse,hashlib,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).parent.resolve()
PINS={'spring-context':'1cf85780301b86f8d876a2dfbfbdd9ee187179cdb361337a2ba4ee56025f6432','spring-core':'27f640340164d74a0e90ee176b75d5a18a93f82fa96f444a757acf0bf3ae7257','spring-web':'152405afabc056dc8007dca8ef105503c7cbbb132f7d1ab75fef3e27eaabd461'}
JAVA='''package sample;
import org.springframework.web.bind.annotation.RestController;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.GetMapping;
@RestController
@RequestMapping("/v1")
public class Orders {
  @GetMapping("/orders")
  public String list(){return "ok";}
}
'''
CHECK='''import org.springframework.web.bind.annotation.*;
public class Check {
 public static void main(String[] args) throws Exception {
 Class<?> c = sample.Orders.class;
 var rest = c.getDeclaredAnnotation(RestController.class);
 var prefix = c.getDeclaredAnnotation(RequestMapping.class);
 var mapped = c.getDeclaredMethod("list").getDeclaredAnnotation(GetMapping.class);
 if(rest==null || !prefix.value()[0].equals("/v1") || !mapped.value()[0].equals("/orders")
 || GetMapping.class.getAnnotation(RequestMapping.class).method()[0]!=RequestMethod.GET) throw new AssertionError();
 System.out.println("GET /v1/orders: reflected annotation metadata only");
 }
}'''
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def run(binary,jars,baseline=None):
    jars=[jars/(name+'-6.2.8.jar')for name in PINS]
    for jar,exp in zip(jars,PINS.values()):assert sha(jar)==exp
    with tempfile.TemporaryDirectory() as w:
        w=Path(w);p=w/'src';p.mkdir();home=w/'home';home.mkdir()
        env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home),GOPROXY='off',GOSUMDB='off',GOTOOLCHAIN='local',GOWORK='off')
        def cmd(*a,cwd=w):return subprocess.check_output(a,cwd=cwd,env=env,text=True,stderr=subprocess.STDOUT).strip()
        def put(f,s):f.parent.mkdir(exist_ok=True,parents=True);f.write_text(s)
        def cli(b,*a):return json.loads(cmd(b,'--db',w/(b.name+sha(b)[:8]+'.db'),'--repo','r',*a))
        def names(b,key):return [(n['filePath'],n['name'],n['startLine']) for n in cli(b,'query',key,'--kind','route')['nodes']]
        j=p/'sample/Orders.java';put(j,JAVA);put(w/'Check.java',CHECK);classes=w/'classes';classes.mkdir();classpath=os.pathsep.join(map(str,jars))
        cmd('javac','-cp',classpath,'-d',classes,j,w/'Check.java')
        reflection=cmd('java','-cp',str(classes)+os.pathsep+classpath,'Check')
        fixtures=HERE.parents[2]/'crates/indexer/tests/gin_fixture'
        core=(fixtures/'gin.go').read_text();app=(fixtures/'app.go').read_text()
        put(p/'gin/go.mod',(fixtures/'go.mod').read_text());gincore=p/'gin/gin.go';ginapp=p/'gin/app.go'
        put(gincore,core.replace('GET(path string,','GET(path, alias string,'))
        put(ginapp,app.replace('GET("/users",','GET("/users", "alias",').replace('GET("/inline",','GET("/inline", "alias",'))
        put(p/'gin/example_test.go','package gin\nimport "testing"\nfunc TestSetup(t *testing.T){setup()}')
        go=cmd('go','test','-count=1','.',cwd=p/'gin');old=None
        if baseline:
            cli(baseline,'index',p);old=names(baseline,'users');assert old and old[0][1]=='GET /users',old
        cold=cli(binary,'index',p);seen=names(binary,'orders');assert seen==[('sample/Orders.java','GET /v1/orders',8)],seen
        assert not names(binary,'users') and cli(binary,'index',p)['revision']==cold['revision']
        with sqlite3.connect((w/(binary.name+sha(binary)[:8]+'.db')).as_uri()+'?mode=ro',uri=True)as db:
            edges=db.execute("select a.name,e.kind,b.qname from edge e join node a on a.repo=e.repo and a.id=e.src join node b on b.repo=e.repo and b.id=e.dst where a.kind='route' and a.path='sample/Orders.java'").fetchall()
            assert edges==[('GET /v1/orders','references','sample::Orders::list')],edges
        put(j,JAVA.replace('org.springframework.web.bind.annotation','not.spring.annotation'));put(gincore,core);put(ginapp,app)
        go2=cmd('go','test','-count=1','.',cwd=p/'gin')
        assert cli(binary,'index',p)['revision']!=cold['revision'] and not names(binary,'orders') and names(binary,'users')==[('gin/app.go','GET /users',10)]
        return dict(cli_sha256=sha(binary),source_sha256=sha(Path(__file__)),spring_artifact_sha256=PINS,artifact_version='6.2.8',runtime=reflection,javac=cmd('javac','-version'),go_version=cmd('go','version'),grouped_formal_and_original_Go_both_typecheck_and_execute=[go,go2],old_cli_sha256=sha(baseline)if baseline else None,old_false_route=old,published_on_current=seen,typed_edges=edges,warm_and_retracted=True)
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('binary',type=Path);a.add_argument('jars',type=Path);a.add_argument('out',type=Path);a.add_argument('--baseline',type=Path);v=a.parse_args();v.out.write_text(json.dumps(run(v.binary.resolve(),v.jars.resolve(),v.baseline.resolve()if v.baseline else None),indent=2)+'\n')
