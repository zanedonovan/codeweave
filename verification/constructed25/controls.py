"""Actual Lua 5.4 and kotlinc/javap for inert pinned/authored fixtures. Never execute user projects."""
import ctypes as C, ctypes.util, hashlib, json, os, sqlite3, subprocess, sys, tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
PIN="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
def sha(p):
    with open(p,"rb")as f:return hashlib.file_digest(f,"sha256").hexdigest()
def sh(s):return hashlib.sha256(s.encode()).hexdigest()
def lua_runtime():
    lib=C.CDLL(ctypes.util.find_library("lua5.4"));ptr=C.c_void_p;i=C.c_int;char=C.c_char_p
    def bind(n,result,args):
        f=getattr(lib,n);f.restype=result;f.argtypes=args;return f
    new=bind("luaL_newstate",ptr,[]);openlibs=bind("luaL_openlibs",None,[ptr]);close=bind("lua_close",None,[ptr])
    load=bind("luaL_loadbufferx",i,[ptr,char,C.c_size_t,char,char])
    call=bind("lua_pcallk",i,[ptr,i,i,i,C.c_ssize_t,ptr])
    top=bind("lua_gettop",i,[ptr]);settop=bind("lua_settop",None,[ptr,i])
    push=bind("lua_pushvalue",None,[ptr,i]);value=bind("lua_tointegerx",C.c_longlong,[ptr,i,C.POINTER(i)])
    version=bind("lua_version",C.c_double,[ptr]);typ=bind("lua_type",i,[ptr,i])
    errstr=bind("lua_tolstring",char,[ptr,i,C.POINTER(C.c_size_t)])
    def execute(s, allow_missing_method=False):
        data=s.encode();st=new();assert st
        try:
            assert version(st)==504;openlibs(st)
            assert load(st,data,len(data),b"@fixture.lua",b"t")==0
            assert call(st,0,-1,0,0,None)==0
            count=top(st);assert count in (1,2);out=[]
            for j in range(1,count+1):
                assert typ(st,j)==6;push(st,j);status=call(st,0,1,0,0,None)
                if status:
                    err=errstr(st,-1,None)
                    assert allow_missing_method and err and b"attempt to call a nil value" in err,err
                    return "nil-method"
                ok=i();out.append(value(st,-1,C.byref(ok)));assert ok.value;settop(st,count)
            return out
        finally:close(st)
    return execute
def measure(up,old,cli,probe,kotlin,preflight=False):
    source=subprocess.check_output(["git","-C",up,"show",PIN+":__tests__/resolution.test.ts"])
    fx=json.loads(subprocess.check_output(["node",H/"fixtures.cjs",up],input=source))
    runtime=lua_runtime();base=fx["Lua (x = T.new(); x:log())"]["src"];both=fx["Lua"]["src"];kt=fx["Kotlin (val x = T())"]["src"]
    with tempfile.TemporaryDirectory()as d:
        w=Path(d);rows=[]
        def run(exe,*args,input=None,expect=True):
            env=dict(os.environ);env.update(NO_COLOR="1",GIT_CONFIG_NOSYSTEM="1")
            if exe==old or preflight:env["LLVM_PROFILE_FILE"]=os.devnull
            p=subprocess.run([exe,*args],input=input,text=True,cwd=w,capture_output=True,env=env,timeout=60)
            assert (p.returncode==0)==expect,(args,p.stderr)
            return p.stdout if expect else p.stderr
        def query(exe,db,*args,ok=True):
            r=run(exe,"--db",db,"--repo","r","--json",*args,expect=ok)
            return json.loads(r)if ok else r
        def edges(exe,db,caller,targetnames,expect):
            g=query(exe,db,"callees",caller)
            ns={n["id"]:n for n in g["nodes"]};rid=g["root"]["id"]
            e=[x for x in g["edges"] if x["from"]["id"]==rid and x["kind"]=="calls" and ns[x["to"]["id"]]["name"] in targetnames]
            seen=[(ns[x["to"]["id"]]["qualifiedName"],x.get("semantics"))for x in e]
            assert seen==expect,(caller,seen,expect,g)
            if exe==cli:
                r=json.loads(run(probe,"callGraph",db,"r",input=json.dumps({"id":rid,"depth":1})))
                by={x["id"]:x for x in r["result"]["nodes"]}
                actual=[(by[x["target"]]["qualifiedName"],x.get("semantics"))for x in r["result"]["edges"]if x["source"]==rid and x["kind"]=="calls" and by[x["target"]]["name"]in targetnames]
                assert actual==seen and r["revision"]==g["revision"],(r,g)
                for x in e:
                    rev=query(exe,db,"callers",x["to"]["id"])
                    assert any(y["from"]==x["from"]and y["to"]==x["to"]and y["line"]==x["line"]and y["column"]==x["column"]and y.get("semantics")==x.get("semantics")for y in rev["edges"])
            return seen
        def snapshot(db):
            con=sqlite3.connect(db.resolve().as_uri()+"?mode=ro",uri=True)
            try:return [*con.execute("SELECT id,revision FROM repo ORDER BY id")], [*con.execute("SELECT id,repo,qname,path FROM node ORDER BY 1,2,3,4")], [*con.execute("SELECT repo,src,dst,kind,line,col,provenance FROM edge ORDER BY 1,2,3,4,5,6,7")]
            finally:con.close()
        project=w/"lua";project.mkdir();f=project/"svc.lua";db=w/"lua.db"
        f.write_text(base);query(old,db,"index",project);edges(old,db,"use",{"log"},[])
        prev=runtime(base);assert prev==[1]
        z=query(cli,db,"sync",project);assert z["published"] or preflight
        if not z["published"]:db=w/"lua-preflight.db";query(cli,db,"index",project)
        result=edges(cli,db,"use",{"log"},[("Logger::log","possible-virtual")])
        rows.append(dict(case="literal-lua",source_sha256=sh(base),runtime=prev,edges=result))
        assert not query(cli,db,"sync",project)["published"]
        f.write_text(both);query(cli,db,"sync",project);assert runtime(both)==[1,2]
        result={n:edges(cli,db,n,{"Log"},[(t+"::Log","possible-virtual")])for n,t in [("useLogger","Logger"),("useOther","Other")]}
        rows.append(dict(case="literal-lua-two-owners",source_sha256=sh(both),runtime=[1,2],edges=result))
        for label,s,wanted in [
            ("swapped",both.replace("local lg = Logger.new()","local lg = Other.new()"),[2,2]),
            ("rebound",both.replace("return lg:Log()","lg=Other.new(); return lg:Log()"),[2,2]),
            ("factory-returns-other",both.replace("setmetatable({}, Logger)","setmetatable({}, Other)"),"nil-method"),
            ("member-replacement",both.replace("return useLogger, useOther","Logger.Log=Other.Log\nreturn useLogger, useOther"),[2,2]),
        ]:
            f.write_text(s);rep=query(cli,db,"sync",project);assert rep["published"];assert runtime(s,allow_missing_method=wanted=="nil-method")==wanted,(label,wanted)
            exp=[("Other::Log","possible-virtual")]if label=="swapped"else []
            found=edges(cli,db,"useLogger",{"Log"},exp)
            rows.append(dict(case=label,source_sha256=sh(s),runtime=wanted,edges=found))
        f.write_text(both);query(cli,db,"sync",project);fresh=w/"fresh-lua.db";query(cli,fresh,"index",project);assert snapshot(db)==snapshot(fresh)
        scip=w/"authority.scip";scip.write_bytes(b"\x12\x09\x0a\x07svc.lua");query(cli,db,"sync",project,"--scip",scip)
        edges(cli,db,"useLogger",{"Log"},[]);assert "SCIP" in query(cli,db,"sync",project,ok=False)
        project=w/"kotlin";project.mkdir();db=w/"kotlin.db";f=project/"Svc.kt";out=w/"class"
        cc=["-Djava.awt.headless=true","-cp",str(kotlin/"lib/*"),"org.jetbrains.kotlin.cli.jvm.K2JVMCompiler","-kotlin-home",str(kotlin),"-jvm-target","17"]
        f.write_text(kt);query(old,w/"old-kt.db","index",project,ok=False)
        def compile_k(s,accepted=True,target="Logger"):
            f.write_text(s);run("java",*cc,"-d",out,f,expect=accepted)
            if accepted:
                code=run("java","-m","jdk.jdeps/com.sun.tools.javap.Main","-classpath",out,"-c","SvcKt")
                assert f"// Method {target}.log:()I" in code,code
                return target+".log:()I"
            return "compiler rejected"
        row=dict(case="literal-kotlin",source_sha256=sh(kt),javap=compile_k(kt));query(cli,db,"index",project)
        row["edges"]=edges(cli,db,"use",{"log"},[("Logger::log",None)]);rows.append(row)
        for label,s,target,compiled,graph in [
            ("other",kt.replace("class Logger", "class Other { fun log(): Int { return 2 } }\nclass Logger").replace("Logger(); return","Other(); return"),"Other",True,[("Other::log",None)]),
            ("mutable",kt.replace("val lg","var lg"),"Logger",True,[]),
            ("private",kt.replace("fun log()","private fun log()"),"Logger",False,[]),
            ("wrong-call-arity",kt.replace("lg.log()","lg.log(7)"),"Logger",False,[]),
            ("restored-kotlin",kt,"Logger",True,[("Logger::log",None)]),
        ]:
            observed=compile_k(s,compiled,target);query(cli,db,"sync",project)
            got=edges(cli,db,"use",{"log"},graph);rows.append(dict(case=label,source_sha256=sh(s),javap=observed,edges=got))
        previous=snapshot(db);f.write_text(kt.replace("return 1 }","return 1+ }"));query(cli,db,"sync",project,ok=False);assert snapshot(db)==previous
        f.write_text(kt);assert not query(cli,db,"sync",project)["published"]
        fresh=w/"fresh-kt.db";query(cli,fresh,"index",project);assert snapshot(fresh)==snapshot(db)
        return dict(upstream=PIN,source_sha256=hashlib.sha256(source).hexdigest(),origins={k:v["origin"]for k,v in fx.items()},driver_sha256=sha(__file__),fixture_sha256=sha(H/"fixtures.cjs"),previous_sha256=sha(old),candidate_sha256=sha(cli),sdk_sha256=sha(probe),lua="liblua5.4 version API 504; authored fixtures only",kotlin_jar_sha256=sha(kotlin/"lib/kotlin-compiler.jar"),cases=rows,scip_authority_synthetic=True,warm_fresh_equal=True,invalid_preserves_previous=True,preflight=preflight)
if __name__=="__main__":
    up,old,cli,probe,kotlin,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(up,old,cli,probe,kotlin,os.environ.get("CW25_PREFLIGHT")=="1");out.write_text(json.dumps(m,indent=2)+"\n");print(len(m["cases"]),"controls passed")
