#!/usr/bin/env python3
"""Compare in-process official libraries with indexed declared-source navigation. No network listener."""
import argparse,hashlib,json,os,shutil,sqlite3,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).parent.resolve()
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def run(exe,tsc,deps):
    with tempfile.TemporaryDirectory() as w:
        w=Path(w);p=w/'project';shutil.copytree(HERE/'fixtures',p);home=w/'home';home.mkdir()
        (w/'node_modules').symlink_to(deps/'node_modules',target_is_directory=True)
        if sha(deps/'package-lock.json')!=sha(HERE/'runtime/package-lock.json'):raise ValueError('dependencies must use committed lock (npm ci --ignore-scripts)')
        env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home))
        def cmd(*a,cwd=w):return subprocess.check_output(a,cwd=cwd,env=env,text=True)
        tsc_version=cmd(tsc,'-v').strip()
        cmd(tsc,'--target','ES2022','--module','commonjs','--moduleResolution','node','--jsx','react-jsx','--experimentalDecorators','--strict','--skipLibCheck','--noEmitOnError','--outDir',w/'out',*sorted(p.glob('*.ts*')))
        shutil.copy2(HERE/'runtime/check.cjs',w/'check.cjs');runtime=json.loads(cmd('node',w/'check.cjs'))
        db=w/'graph.db'
        def cli(*a):return json.loads(cmd(exe,'--repo','r','--db',db,*a))
        def ledger():
            with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)as c:
                return c.execute("SELECT a.path,a.name,e.kind,b.path,b.name FROM edge e JOIN node a ON a.repo=e.repo AND a.id=e.src JOIN node b ON b.repo=e.repo AND b.id=e.dst WHERE a.kind='route' ORDER BY 1,2,3,4,5").fetchall()
        def nav():
            return {k:[(n['filePath'],n['name'],n['startLine'])for n in cli('query',k,'--kind','route')['nodes']]for k in ('dashboard','login','ready','wrong-static-guess','actual-value')}
        cold=cli('index',p);actual=ledger();seen=nav()
        assert actual==[('controller.ts','GET /v1/ready','references','controller.ts','ready'),('data.tsx','/dashboard','references','View.tsx','View'),('data.tsx','/login','references','View.tsx','View')],actual
        assert seen=={'dashboard':[('data.tsx','/dashboard',5)],'login':[('data.tsx','/login',6)],'ready':[('controller.ts','GET /v1/ready',4)],'wrong-static-guess':[],'actual-value':[]},seen
        assert cli('index',p)['revision']==cold['revision'] and ledger()==actual and nav()==seen
        # These edits intentionally remove valid runtime package evidence; graph must retract, not silently use the previous cache.
        for f,old,new in [('controller.ts','@nestjs/common','unknown-nest'),('data.tsx','react-router-dom','unknown-router')]:
            t=p/f;s=t.read_text();assert old in s;t.write_text(s.replace(old,new))
        assert cli('index',p)['revision']!=cold['revision'] and not ledger() and not any(nav().values())
        return dict(cli_sha256=sha(exe),source_sha256={str(x.relative_to(HERE)):sha(x)for x in [*sorted((HERE/'fixtures').glob('*')),*sorted((HERE/'runtime').glob('*')),Path(__file__).resolve()]if x.is_file()},node=cmd('node','--version').strip(),compiler=tsc_version,dependencies=json.loads((deps/'package.json').read_text())['dependencies'],typecheck='strict application check, real library declarations, skipLibCheck on dependency internals',runtime=runtime,public_query=seen,typed_edges=actual,warm_same_revision=True,removing_package_bindings_retracts=True)
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('binary',type=Path);a.add_argument('tsc',type=Path);a.add_argument('dependencies',type=Path);a.add_argument('out',type=Path);v=a.parse_args()
    v.out.write_text(json.dumps(run(v.binary.resolve(),v.tsc.resolve(),v.dependencies.resolve()),indent=2)+'\n');print('Official Nest/Router runtime, real TS checker and CLI/graph cold/warm controls passed.')
