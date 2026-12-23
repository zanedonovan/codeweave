"""Public CLI and two compilers on unchanged #2809; never execute fixture code."""
from pathlib import Path
import hashlib,json,subprocess,sys,tempfile
H=Path(__file__).resolve().parent
SHARED=H.parent/'explicit_imports22'
sys.path.insert(0,str(SHARED))
from clang_observations import Frontend
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
QUAL='simulator::ManifestStartup::Apply'
def invoke(*args,expect=0):
    p=subprocess.run(args,capture_output=True,text=True,timeout=40)
    assert (p.returncode==0)==(expect==0),(args,p.stderr,p.stdout)
    return p
def sha(data): return hashlib.sha256(data).hexdigest()
def measure(cli,up):
    source=invoke('git','-C',up,'show',PIN+':__tests__/resolution.test.ts').stdout
    helper=SHARED/'fixture.cjs'
    literal=json.loads(subprocess.check_output(['node',helper,up,'2809'],input=source.encode(),timeout=20))['2809']
    cc=Frontend()
    with tempfile.TemporaryDirectory() as d:
        t=Path(d);proj=t/'src';proj.mkdir();db=t/'snap.db'
        for f,s in literal.items():(proj/f).write_text(s)
        def compile(file,obj):invoke('g++','-std=c++17','-c',proj/file,'-o',t/obj)
        def command(*args):return json.loads(invoke(cli,'--db',db,'--repo','r',*args,'--json').stdout)
        def incident(action):
            command(action,proj)
            r=command('callers',QUAL,'-f','manifest_startup.cpp');assert not r['truncated']
            assert r['root']['filePath']=='manifest_startup.cpp'
            return [(v['filePath'],v['qualifiedName'])for v in r['nodes']]
        before=incident('index'); assert before==[('main.cpp','run')], before
        compile('main.cpp','use.o');compile('manifest_startup.cpp','def.o');invoke('g++','-r',t/'use.o',t/'def.o','-o',t/'joined.o')
        def linkage(p,k):
            return [r.split(' '+k+' ',1)[1] for r in invoke('nm','-C',t/p).stdout.splitlines() if ' '+k+' ' in r and QUAL in r]
        uses=linkage('use.o','U');defs=linkage('def.o','T')
        assert len(uses)==1 and uses==defs==linkage('joined.o','T') and not linkage('joined.o','U')
        def clang(file,ty):
            x=cc.xrefs(proj/file);assert x['errors']==0
            return next(v for v in x['rows']if v[:2]==[ty,file])
        use=clang('main.cpp','call');dst=clang('manifest_startup.cpp','method');assert use[-1] and use[3]==dst[3]
        header=proj/'manifest_startup.h';header.write_text(literal[header.name].replace('static Output Apply','static Output Apply(int);\n    static Output Apply'))
        other=clang('main.cpp','call')
        assert other[3]!=dst[3] and incident('sync')==[]
        header.write_text(literal[header.name]);assert incident('sync')==before
        incr=proj/'main.cpp';incr.write_text(literal['main.cpp'].replace('"manifest_startup.h"','"absent.h"'))
        miss=invoke('g++','-std=c++17','-fsyntax-only',incr,expect=1)
        assert 'absent.h' in miss.stderr and incident('sync')==[]
        incr.write_text(literal['main.cpp']);assert incident('sync')==before
    return dict(upstream=PIN,original_case='resolution.test.ts:2809',original_suite_sha256=sha(source.encode()),original_files={k:sha(v.encode())for k,v in literal.items()},cli_sha256=sha(cli.read_bytes()),verifier_sha256={p.name:sha(p.read_bytes())for p in (Path(__file__),helper,SHARED/'clang_observations.py',H.parent/'local_php_scala/translation_units.py')},gxx=invoke('g++','--version').stdout.splitlines()[0],compiler_relocatable_link=uses,libclang=cc.string(cc.getClangVersion()),referenced=use,definition=dst,overload_referenced=other,observed_cli_pairs=before,withdraw_overload=True,withdraw_missing_header=True,restore_both=True)
if __name__=='__main__':
    cli,up,out=map(lambda x:Path(x).resolve(),sys.argv[1:]);result=measure(cli,up);out.write_text(json.dumps(result,indent=2)+'\n');print(result['observed_cli_pairs'],result['libclang'])
