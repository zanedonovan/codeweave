"""Both toolchains receive only fixed verifier-authored arguments; no flags/commands are read back from project JSON for execution."""
import argparse,ctypes as C,ctypes.util,hashlib,json,os,sqlite3,subprocess,tempfile
from pathlib import Path
class String(C.Structure):
    _fields_=[("ptr",C.c_void_p),("flags",C.c_uint)]
class Frontend:
    def __init__(self):
        dll=C.CDLL(ctypes.util.find_library("clang-19"));self.dll=dll
        p=C.c_void_p;pp=C.POINTER;u=C.c_uint
        self.visit=C.CFUNCTYPE(None,p,p,u,p)
        for name,ret,*args in [
                ("createIndex",p,C.c_int,C.c_int),("disposeIndex",None,p),
                ("parseTranslationUnit2",C.c_int,p,C.c_char_p,pp(C.c_char_p),C.c_int,p,u,u,pp(p)),
                ("disposeTranslationUnit",None,p),("getNumDiagnostics",u,p),("getDiagnostic",p,p,u),
                ("getDiagnosticSeverity",u,p),("disposeDiagnostic",None,p),("getInclusions",None,p,self.visit,p),
                ("getFileName",String,p),("getCString",C.c_char_p,String),("disposeString",None,String),
                ("getClangVersion",String)]:
            f=getattr(dll,"clang_"+name);f.restype=ret;f.argtypes=args;setattr(self,name,f)
    def string(self,s):
        try:return (self.getCString(s)or b"").decode()
        finally:self.disposeString(s)
    def observe(self,root,tu,flags):
        idx=self.createIndex(0,0);p=C.c_void_p()
        try:
            words=["-xc++","-nostdinc",*flags];argv=(C.c_char_p*len(words))(*(os.fsencode(x)for x in words))
            assert self.parseTranslationUnit2(idx,os.fsencode(root/tu),argv,len(argv),None,0,0,C.byref(p))==0
            error=False
            for i in range(self.getNumDiagnostics(p)):
                d=self.getDiagnostic(p,i); error|=self.getDiagnosticSeverity(d)>=3;self.disposeDiagnostic(d)
            deps=[]
            @self.visit
            def add(f,stack,length,ignored):
                if length==1:deps.append(self.string(self.getFileName(f)))
            self.getInclusions(p,add,None)
            return sorted(str(Path(x).relative_to(root)) for x in deps),error
        finally:
            if p.value:self.disposeTranslationUnit(p)
            self.disposeIndex(idx)

def exe(cli,db,*args):
    return json.loads(subprocess.check_output([cli,"--db",db,"--repo","r","--json",*args],text=True,timeout=60))
def read(db):
    with sqlite3.connect(f"file:{db}?mode=ro",uri=True)as c:
        return sorted(list(row)for row in c.execute("SELECT a.path,b.path,e.line,e.col FROM edge e JOIN node a ON a.id=e.src AND a.repo=e.repo JOIN node b ON b.id=e.dst AND b.repo=e.repo WHERE e.repo='r' AND e.kind='imports' AND a.kind='file' AND b.kind='file'"))
def sha(p):
    with p.open("rb")as f:return hashlib.file_digest(f,"sha256").hexdigest()
def measure(cli,upstream):
    rows=[];cl=Frontend()
    with tempfile.TemporaryDirectory()as tmp:
        w=Path(tmp);p=w/"project";p.mkdir();db=w/"archive";cfg=p/"compile_commands.json"
        def put(name,s):
            f=p/name;f.parent.mkdir(parents=True,exist_ok=True);f.write_text(s);return f
        for n in ["first","second","quoted"]:
            for f in ["lib/x.h","lib/y.hpp"]:put(n+"/"+f,"int prototype();\n")
        put("src/a.cpp",'#include "lib/x.h"\n#include <lib/y.hpp>\nint a(){return 1;}\n')
        put("src/b.cpp",'#include "lib/x.h"\nint b(){return 2;}\n')
        put(".gitignore","src/lib/\n")
        # Expected declaration coordinates are in the original consumer, 1-based line / 0-based UTF16.
        def observe(label,flags,expected,check_compilers=True):
            result=exe(cli,db,"sync" if db.exists()else"index",p)
            fresh=w/("fresh-"+str(len(rows)));r=exe(cli,fresh,"index",p)
            raw=read(db);assert result["revision"]==r["revision"] and raw==read(fresh)==sorted(expected),(label,raw,expected)
            for src,dst,line,col in raw:
                nav=exe(cli,db,"callers","file:"+dst)
                assert any(e["kind"]=="imports" and e["from"]["id"]=="file:"+src and (e["line"],e["column"])==(line,col) for e in nav["edges"]),(label,nav)
            observations={}
            if check_compilers:
                for tu,names in flags.items():
                    trusted=[]
                    for mode,name in names:trusted.extend([mode,str(p/name)])
                    proc=subprocess.run(["g++","-MM","-nostdinc",*trusted,str(p/tu)],capture_output=True,timeout=20,text=True)
                    refs,invalid=cl.observe(p,tu,trusted)
                    assert (proc.returncode!=0)==invalid,(label,tu,proc.stderr,refs)
                    if not invalid:
                        gcc=sorted(str(Path(x).relative_to(p)) for x in proc.stdout.replace("\\\n"," ").split()[1:] if Path(x).is_absolute() and Path(x)!=p/tu)
                        assert gcc==refs,(label,gcc,refs)
                    observations[tu]=dict(headers=refs,compiler_missing=bool(invalid))
                    # An ignored first header is genuinely chosen by GCC/Clang, deliberately not exposed by Codeweave.
                    if not invalid:
                        visible=[d for d in refs if not d.startswith("src/lib/")]
                        assert sorted(d for src,d,_,_ in raw if src==tu)==sorted(visible),(label,tu,raw,refs)
            rows.append(dict(case=label,revision=result["revision"],edges=raw,toolchains=observations))
        a="src/a.cpp";b="src/b.cpp"
        def comp(tu,dirs):
            return dict(directory=str(p),file=tu,arguments=["clang++",*[opt+path for opt,path in dirs],"-c",tu])
        roots={a:[("-I","first"),("-iquote","quoted"),("-I","second")],b:[("-I","second"),("-I","first")]}
        ar,br=map(lambda k:comp(k,roots[k]),(a,b));base=json.dumps([ar,br]);cfg.write_text(base)
        initial=[[a,"quoted/lib/x.h",1,0],[a,"first/lib/y.hpp",2,0],[b,"second/lib/x.h",1,0]]
        observe("ordered-per-tu",roots,initial);observe("unchanged",roots,initial)
        assert rows[-1]["revision"]==rows[-2]["revision"]
        h=put("src/lib/x.h","int cannot_disclose();\n")
        observe("ignored-first-header",roots,[initial[1]]);h.unlink()
        cfg.write_text(json.dumps([br,dict(ar,arguments=["clang++","-Isecond","-c",a])]))
        observe("config-only-retarget",{**roots,a:[("-I","second")]},[[a,"second/lib/x.h",1,0],[a,"second/lib/y.hpp",2,0],initial[2]])
        cfg.write_text(json.dumps([ar,br,dict(ar,arguments=["clang++","-Ifirst","-c",a])]))
        observe("uncertain-duplicate",{},[initial[2]],False)
        marker=w/"not-created";cfg.write_text(json.dumps([dict(directory=str(p),file=a,command="g++ -Ifirst -c "+a+"; touch "+str(marker)),br]))
        observe("inert-command",{},[initial[2]],False);assert not marker.exists()
        cfg.unlink();observe("no-flags-missing-include",{a:[],b:[]},[])
        cfg.write_text(base);observe("restore",roots,initial);assert rows[-1]["revision"]==rows[0]["revision"]
        # Pass argv that is independent of compile_commands, never execute a command taken from disk.
        repo=w/"pinned";repo.mkdir();original=subprocess.check_output(["git","-C",upstream,"show","0be8aa41994daa80a3f2262bed4c6ff12dc4494b:__tests__/resolution.test.ts"])
        body=json.loads(subprocess.check_output(["node",Path(__file__).with_name("fixture.cjs"),upstream],input=original))
        for rel,text in body.items():
            dest=repo/rel;dest.parent.mkdir(parents=True,exist_ok=True);dest.write_text(text)
        db2=w/"pinned.db";name="src/main.cpp";old=exe(cli,db2,"index",repo);assert read(db2)==[]
        pre=subprocess.run(["g++","-MM",name],cwd=repo,text=True,capture_output=True,timeout=30)
        assert pre.returncode and "utils.h" in pre.stderr
        (repo/"compile_commands.json").write_text(json.dumps([{"directory":str(repo),"file":name,"arguments":["g++","-Iinclude","-c",name]}]))
        fixed=exe(cli,db2,"sync",repo)
        deps=subprocess.check_output(["g++","-MM","-Iinclude",name],cwd=repo,text=True,timeout=30)
        assert "include/utils.h" in deps and read(db2)==[[name,"include/utils.h",1,0]]
        cold=w/"pinned-fresh";assert exe(cli,cold,"index",repo)["revision"]==fixed["revision"] and read(db2)==read(cold) and old["revision"]!=fixed["revision"]
        rows.append(dict(case="pinned-3171-unflagged-and-explicit-I",original_headers=[],corrected=read(db2),upstream_source_sha256=hashlib.sha256(original).hexdigest(),
                         file_sha256={k:sha(repo/k) for k in sorted(body)},compiler_original="missing utils.h",compiler_corrected="include/utils.h"))
    return dict(binary_sha256=sha(cli),driver_sha256=sha(Path(__file__)),fixture_reader_sha256=sha(Path(__file__).with_name("fixture.cjs")),clang=cl.string(cl.getClangVersion()),
                gcc=subprocess.check_output(["g++","-dumpfullversion"],text=True).strip(),rows=rows)
if __name__=="__main__":
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument("binary",type=Path);ap.add_argument("output",type=Path);ap.add_argument("--upstream",type=Path,default=Path(__file__).resolve().parents[3]/"upstream");a=ap.parse_args()
    d=measure(a.binary.resolve(),a.upstream.resolve());a.output.write_text(json.dumps(d,indent=2)+"\n");print(len(d["rows"]),"cold/warm variants")
