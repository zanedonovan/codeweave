#!/usr/bin/env python3
"""Verify the same YAML+PHP source independently; no application, listener or plugins loaded."""
import io,tarfile
import argparse,hashlib,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
import yaml
PHP=r"""<?php
namespace Drupal\news\Controller;
class Article {
    public function show(){return "news";}
}
class Another {
    public function show(){return "wrong";}
}
"""
CONFIG=r"""news.read:
  path: '/story'
  defaults:
    _controller: '\Drupal\news\Controller\Article::show'
    _title: 'private fixture marker'
  requirements:
    _permission: 'read content'
"""
PINS={'php.deb':'111191e9eec53db65198f9a38a15dcbd498935be88e2fa83336ba142fd5ae152','argon.deb':'a54a6640be69c29c1e43b14ee464484a6f20e33fe73200c02949cfeb03228547'}
def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def measure(cli,system,old=None):
    assert all(digest(system/k)==v for k,v in PINS.items())
    exe=system/'unpacked/usr/bin/php8.4';lib=system/'unpacked/usr/lib/x86_64-linux-gnu'
    for package,filename in [('php.deb','usr/bin/php8.4'),('argon.deb','usr/lib/x86_64-linux-gnu/libargon2.so.1')]:
        with tarfile.open(fileobj=io.BytesIO(subprocess.check_output(['dpkg-deb','--fsys-tarfile',system/package]))) as t:
            assert hashlib.sha256(t.extractfile('./'+filename).read()).hexdigest()==digest(system/'unpacked'/filename)
    env=dict(os.environ,LD_LIBRARY_PATH=str(lib))
    def php(*args):return subprocess.check_output([exe,'-n',*args],text=True,env=env).strip()
    with tempfile.TemporaryDirectory()as w:
        w=Path(w);repo=w/'repo';mod=repo/'web/modules/custom/news';c=mod/'src/Controller/Article.php';c.parent.mkdir(parents=True)
        (repo/'composer.json').write_text('{"require":{"drupal/core-recommended":"~10.5"}}')
        route=mod/'news.routing.yml';route.write_text(CONFIG);c.write_text(PHP)
        h=yaml.safe_load(CONFIG)['news.read']['defaults']['_controller']
        reflect=r"""require $argv[1]; [$c,$m]=explode("::",$argv[2]); $r=new ReflectionMethod($c,$m); if(!$r->isPublic()||$r->isStatic())exit(2); echo json_encode([$r->getDeclaringClass()->getName(),$r->getName(),$r->getStartLine(),$r->invoke(new $c)]);"""
        proof=json.loads(php('-r',reflect,str(c),h));assert proof==[r'Drupal\news\Controller\Article','show',4,'news'],proof
        def cmd(b,*args):
            db=w/(digest(b)[:16]+'.db')
            return json.loads(subprocess.check_output([b,'--db',db,'--repo','r',*args],text=True))
        def edges(b):
            db=w/(digest(b)[:16]+'.db')
            with sqlite3.connect(db.as_uri()+'?mode=ro',uri=True)as conn:return conn.execute("select a.name,e.kind,b.name,b.path,b.start_line from edge e join node a on a.repo=e.repo and a.id=e.src join node b on b.repo=e.repo and b.id=e.dst where a.kind='route' and a.path like '%.routing.yml' and e.kind='references' order by b.start_line").fetchall()
        def state(b):return cmd(b,'index',repo)['revision']
        cold=state(cli);graph=edges(cli);assert graph==[('/story','references','show','web/modules/custom/news/src/Controller/Article.php',4)],graph
        assert state(cli)==cold and len(cmd(cli,'query','story','--kind','route')['nodes'])==1
        query=cmd(cli,'node','--file','web/modules/custom/news/news.routing.yml');assert 'private fixture marker' not in json.dumps(query)
        false='not_a_route:\n  note: |\n    path: /from-scalar\n    _controller: '+h+'\n'
        route.write_text(false);assert state(cli)!=cold and not edges(cli) and not cmd(cli,'query','from-scalar','--kind','route')['nodes']
        oldfalse=None
        if old:
            state(old);oldfalse=[n['name']for n in cmd(old,'query','from-scalar','--kind','route')['nodes']];assert oldfalse==['/from-scalar'],oldfalse
        route.write_text(CONFIG);c.write_text(PHP.replace('public function show','private function show',1));state(cli);assert not edges(cli)
        status=subprocess.run([exe,'-n','-r',reflect,str(c),h],capture_output=True,env=env);assert status.returncode==2
        return dict(cli_sha256=digest(cli),prechange_cli_sha256=digest(old)if old else None,prechange_spurious_scalar_route=oldfalse,script_sha256=digest(Path(__file__)),php_packages=PINS,php_cli_sha256=digest(exe),php_version=php('-v').splitlines()[0],yaml_version=yaml.__version__,php_source_sha256=hashlib.sha256(PHP.encode()).hexdigest(),yaml_source_sha256=hashlib.sha256(CONFIG.encode()).hexdigest(),reflection=proof,edges=graph,negative_private_php_exit=status.returncode,warm_retraction=True,scope='Actual PHP -n reflection/invocation of the trusted fixture only, no Drupal runtime, Container or HTTP registration.')
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('cli',type=Path);a.add_argument('system',type=Path);a.add_argument('out',type=Path);a.add_argument('--baseline',type=Path);v=a.parse_args();v.out.write_text(json.dumps(measure(v.cli.resolve(),v.system.resolve(),v.baseline.resolve()if v.baseline else None),indent=2)+'\n')
