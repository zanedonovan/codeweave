"""Explicit-source import/module controls. Only pinned literal fixtures or verifier-authored code run."""
from pathlib import Path
import hashlib,json,os,subprocess,sys,tempfile,sqlite3
from clang_observations import Frontend
H=Path(__file__).resolve().parent
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
WHEELS={'Django-4.0-py3-none-any.whl':'59304646ebc6a77b9b6a59adc67d51ecb03c5e3d63ed1f14c909cdfda84e8010','asgiref-3.8.1-py3-none-any.whl':'3e1e3ecc849832fe52ccf2cb6686b7a55f82bb1d6aee72a58826471390335e47','sqlparse-0.5.3-py3-none-any.whl':'cf2196ed3418f3ba5de6af7e82c694a9fbdbfecccdfc72e281548517081f16ca'}
def sha(b):return hashlib.sha256(b).hexdigest()
def run(cmd,cwd=None,env=None,input=None,ok=True):
    p=subprocess.run(cmd,cwd=cwd,env=env,input=input,capture_output=True,text=True,timeout=60)
    if ok:assert p.returncode==0,(cmd,p.stderr,p.stdout)
    return p
def lit(up,group,lines):
    source=run(['git','-C',up,'show',PIN+':__tests__/'+group+'.test.ts']).stdout
    return json.loads(run(['node',H/'fixture.cjs',up,*map(str,lines)],input=source).stdout)
def save(p,files):
    for f,s in files.items():
        dest=p/f;dest.parent.mkdir(parents=True,exist_ok=True);dest.write_text(s)
def graph(cli,repo,db):
    res=run([cli,'--db',db,'--repo','r','index',repo,'--json'])
    with sqlite3.connect(f'{db.as_uri()}?mode=ro',uri=True)as c:
        sql="select a.path,a.qname,e.kind,e.line,b.path,b.qname from edge e join node a on a.repo=e.repo and a.id=e.src join node b on b.repo=e.repo and b.id=e.dst where a.path<>b.path order by 1,2,3,4,5,6"
        return c.execute(sql).fetchall()
def measure(up,cli,sdk,wheels):
    inputs=lit(up,'extraction',[5908,5935,5962,6373,6408,6438]);inputs.update(lit(up,'resolution',[2809,3226]))
    out={};cl=Frontend()
    with tempfile.TemporaryDirectory() as td:
        w=Path(td)
        for k,files in inputs.items():
            repo=w/('r'+k);save(repo,files);facts=graph(cli,repo,w/(k+'.db'));row=out[k]={'files':{p:sha(s.encode())for p,s in files.items()},'native_cross_file_sites':facts}
            def cs(f):return [e for e in facts if e[2]=='calls' and e[4]==f]
            if k=='5962' or k=='5908':
                snippet=('from app.api.routes import authentication as m; from app.api.routes import api as caller; assert caller.ROUTER is m' if k=='5962' else 'from conduit.apps import app; from conduit.apps import signals as m')
                val=run([sys.executable,'-I','-c',"import sys,pathlib;root=pathlib.Path(sys.argv[1]);sys.path.insert(0,str(root));"+snippet+"; print(pathlib.Path(m.__spec__.origin).relative_to(root))",repo]).stdout.strip()
                caller='app/api/routes/api.py' if k=='5962' else 'conduit/apps/app.py'
                assert any(e[0]==caller and e[4]==val and e[2]=='imports' for e in facts),facts
                row['cpython_chosen']=val
                if k=='5962':
                    assert not any(e[0]==caller and 'dependencies/authentication' in e[4] for e in facts)
                    init=repo/'app/api/routes/__init__.py';init.write_text("authentication = object()\n")
                    alternate=run([sys.executable,'-I','-c',"import sys;sys.path.insert(0,sys.argv[1]);from app.api.routes.api import ROUTER;print(type(ROUTER).__name__)",repo]).stdout.strip()
                    after=graph(cli,repo,w/(k+'.db'));assert alternate=='object' and not any(e[0]==caller and e[4]==val for e in after)
                    assert after==graph(cli,repo,w/(k+'fresh.db'));row['warm_reexport_vs_fresh']=True
            elif k=='5935':
                for wheel,digest in WHEELS.items():assert sha((wheels/wheel).read_bytes())==digest,wheel
                prefix="import sys;sys.path[:0]=sys.argv[1:];from django.conf import settings;settings.configure(ROOT_URLCONF='urls',SECRET_KEY='test');from django.urls import resolve;"
                args=[sys.executable,'-I','-c',prefix+"print(resolve('/app/').func.__module__)",repo,*[wheels/n for n in WHEELS]]
                old=run(args,ok=False);assert old.returncode and "cannot import name 'url'" in old.stderr,old.stderr
                assert not any(e[0]=='urls.py' and e[4]=='app/urls.py' for e in facts)
                for f in ['urls.py','app/urls.py']:
                    p=repo/f;s=p.read_text().replace('django.conf.urls import','django.urls import').replace(' url\n',' re_path\n').replace('[url(', '[re_path(')
                    p.write_text(s)
                row['literal_import_error']=next(x for x in old.stderr.splitlines() if x.startswith('ImportError:')).split(' (')[0]
                corrected=run(args);assert corrected.stdout.strip()=='app.views';row['corrected_django_resolver']=corrected.stdout.strip()
                row['corrected_native_include_edge']=any(e[0]=='urls.py' and e[4]=='app/urls.py' for e in graph(cli,repo,w/(k+'.db')))
                assert row['corrected_native_include_edge']
            elif k in ['6373','6408','6438']:
                mir=w/(k+'.mir')
                x=run(['rustc','--crate-name','fixture','--edition=2021','--crate-type=lib','--emit=mir',repo/'src/lib.rs','-o',mir],ok=False)
                if k=='6438':
                    assert x.returncode!=0 and 'cannot find macro' in x.stderr and 'rocket' in x.stderr
                    row['rustc_missing']=[m for m in ['routes','catchers','rocket']if m in x.stderr]
                else:
                    assert x.returncode==0,x.stderr;t=mir.read_text();lineage=['users::router','profiles::router'] if k=='6373' else ['find']
                    assert all(v in t for v in lineage),t
                    targets=['src/http/users.rs','src/http/profiles.rs'] if k=='6373' else ['src/database/profiles.rs']
                    assert all(len(cs(f))==1 for f in targets),facts;row['rustc_mir']=lineage
            elif k=='2809':
                a=cl.xrefs(repo/'main.cpp');b=cl.xrefs(repo/'manifest_startup.cpp');assert not a['errors'] and not b['errors']
                use=next(r for r in a['rows']if r[0]=='call');target=next(r for r in b['rows'] if r[:2]==['method','manifest_startup.cpp'])
                assert use[-1] and use[3]==target[3];row['libclang_use']=use;row['libclang_definition']=target
                row['native_exact_target']=any(e[0]=='main.cpp' and e[5]=='simulator::ManifestStartup::Apply' and e[2]=='calls' for e in facts)
            elif k=='3226':
                ast=cl.xrefs(repo/'lib.hpp');assert not ast['errors']
                actual=[(r[1],r[2]) for r in ast['rows']if r[0]=='base'];assert sorted(actual)==sorted([('Widget','Base'),('App','CRTPBase'),('Node','Base'),('Both','Base'),('Both','Plain')]),actual
                row['libclang_actual_canonical_bases']=ast['rows']
        # Actual class lookup with and without the selected classpath, never a repository-provided command.
        j=w/'jvm';save(j,{'com/acme/Model.java':'package com.acme; public final class Model {}','Use.java':'import com.acme.Model; class Use {Model model;}'})
        run(['javac','-proc:none','-d',j/'classes',j/'com/acme/Model.java'])
        assert run(['javac','-proc:none','-classpath',j/'classes','-d',j/'classes',j/'Use.java']).returncode==0
        bad=run(['javac','-proc:none','-sourcepath',j/'empty','-classpath',j/'empty','-d',j/'classes',j/'Use.java'],ok=False);assert bad.returncode and 'does not exist' in bad.stderr
        key=json.loads(run([sdk],input=json.dumps({'op':'jvmKey','ref':dict(language='java',referenceName='com.acme.Model',referenceKind='imports')})).stdout)
        assert key=='com.acme::Model';out['javac']=dict(declared_catalog_key=key,absent_classpath_rejected=True)
        # Official Kotlin 2.2.21 distribution (installer and repository scripts are never executed).
        kotlin_home=wheels.parent/'kotlinc22/kotlinc';assert (kotlin_home/'lib/kotlin-compiler.jar').is_file(),kotlin_home
        kotlinc=['java','-Djava.awt.headless=true','-cp',str(kotlin_home/'lib/*'),'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler','-kotlin-home',str(kotlin_home),'-jvm-target','17']
        versions=run([*kotlinc,'-version']).stderr.splitlines();assert any('2.2.21' in v for v in versions)
        save(j,{'OtherName.kt':'package com.project.types; class Entry; fun helper(): Int = 1',
                'Caller.kt':'package client; import com.project.types.Entry; import com.project.types.helper; import com.acme.Model; fun use(e: Entry,m: Model): Int=helper()'})
        run([*kotlinc,'-classpath',j/'classes','-d',j/'kt-classes',j/'OtherName.kt',j/'Caller.kt'])
        # Use the actual compiled JVM descriptor/owner and a second compilation with no Java classpath.
        dis=run(['java','-m','jdk.jdeps/com.sun.tools.javap.Main','-classpath',str(j/'kt-classes')+os.pathsep+str(j/'classes'),'-s','-c','client.CallerKt']).stdout
        assert '(Lcom/project/types/Entry;Lcom/acme/Model;)I' in dis and 'com/project/types/OtherNameKt.helper:()I' in dis,dis
        missing=run([*kotlinc,'-classpath',j/'empty','-d',j/'kt-bad',j/'OtherName.kt',j/'Caller.kt'],ok=False)
        assert missing.returncode and 'unresolved reference' in missing.stderr.lower(),missing.stderr
        out['kotlinc']={'compiler':next(v for v in versions if '2.2.21' in v),'jar_sha256':sha((kotlin_home/'lib/kotlin-compiler.jar').read_bytes()),'actual_descriptor':'(Lcom/project/types/Entry;Lcom/acme/Model;)I','actual_methodref':'com/project/types/OtherNameKt.helper:()I','absent_java_classpath_rejected':True}
        ts=w/'typescript';save(ts,{'from.ts':"import {v} from './target'\n",'target.ts':'export const v=1','target/index.ts':'export const v=2'})
        node="const ts=require(require.resolve('typescript',{paths:[process.argv[1]]}));console.log(ts.resolveModuleName('./target',process.argv[2]+'/from.ts',{moduleResolution:ts.ModuleResolutionKind.Node10},ts.sys).resolvedModule.resolvedFileName)"
        tsdir=run(['node','-e',node,up,ts]).stdout.strip()
        selected=json.loads(run([sdk],input=json.dumps(dict(op='path',lang='typescript',spec='./target',**{'from':'from.ts'},files=['target.ts','target/index.ts']))).stdout)
        assert Path(tsdir).relative_to(ts).as_posix()==selected=='target.ts';out['typescript']={'winner':selected}
    return dict(observations=out,upstream=PIN,binary_sha256=sha(cli.read_bytes()),sdk_sha256=sha(sdk.read_bytes()),program_sha256={str(v.resolve().relative_to(H.parents[1])):sha(v.read_bytes())for v in [H/'fixture.cjs',H/'clang_observations.py',Path(__file__),H.parent/'local_php_scala/translation_units.py',H.parent/'local_php_scala/check.py']},rustc=run(['rustc','-V']).stdout.strip(),python=sys.version,libclang=cl.string(cl.getClangVersion()),javac=run(['javac','-version']).stdout.strip(),django_wheels=WHEELS)
if __name__=='__main__':
    up,cli,sdk,wheels,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);res=measure(up,cli,sdk,wheels);out.write_text(json.dumps(res,indent=2)+'\n');print({k:v.get('native_exact_target','ok')for k,v in res['observations'].items()})
