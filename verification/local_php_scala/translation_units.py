"""Ask actual libclang for the target of an exact call in each original TU. Never link the ODR-inconsistent originals."""
import argparse,sqlite3,ctypes as C,ctypes.util,hashlib,json,os,subprocess,tempfile
from pathlib import Path
import check
class Cursor(C.Structure):_fields_=[('kind',C.c_uint),('xdata',C.c_int),('ptrs',C.c_void_p*3)]
class Location(C.Structure):_fields_=[('ptrs',C.c_void_p*2),('offset',C.c_uint)]
class Range(C.Structure):_fields_=[('ptrs',C.c_void_p*2),('begin',C.c_uint),('end',C.c_uint)]
class String(C.Structure):_fields_=[('ptr',C.c_void_p),('flags',C.c_uint)]
class Frontend:
    def __init__(self):
        self.dll=C.CDLL(ctypes.util.find_library('clang-19'));p=C.c_void_p;i=C.c_int;u=C.c_uint;pp=C.POINTER
        self.visit_cb=C.CFUNCTYPE(u,Cursor,Cursor,p)
        methods=[('createIndex',p,i,i),('disposeIndex',None,p),('parseTranslationUnit2',i,p,C.c_char_p,pp(C.c_char_p),i,p,u,u,pp(p)),('disposeTranslationUnit',None,p),('getNumDiagnostics',u,p),('getDiagnostic',p,p,u),('getDiagnosticSeverity',u,p),('disposeDiagnostic',None,p),('getTranslationUnitCursor',Cursor,p),('visitChildren',u,Cursor,self.visit_cb,p),('getCursorSpelling',String,Cursor),('getCursorReferenced',Cursor,Cursor),('getCursorExtent',Range,Cursor),('getRangeStart',Location,Range),('getFileLocation',None,Location,pp(p),pp(u),pp(u),pp(u)),('getFileName',String,p),('getCString',C.c_char_p,String),('disposeString',None,String),('CXXMethod_isStatic',u,Cursor),('getClangVersion',String)]
        for n,*sig in methods:
            m=getattr(self.dll,'clang_'+n);m.restype=sig[0];m.argtypes=sig[1:];setattr(self,n,m)
    def string(self,s):
        try:return (self.getCString(s)or b'').decode()
        finally:self.disposeString(s)
    def loc(self,c):
        f=C.c_void_p();line=C.c_uint();col=C.c_uint();off=C.c_uint();self.getFileLocation(self.getRangeStart(self.getCursorExtent(c)),C.byref(f),C.byref(line),C.byref(col),C.byref(off));return self.string(self.getFileName(f)),line.value,col.value-1
    def inspect(self,path):
        idx=self.createIndex(0,0);tu=C.c_void_p()
        try:
            args=(C.c_char_p*2)(b'-xc++',b'-std=c++17');assert self.parseTranslationUnit2(idx,os.fsencode(path),args,2,None,0,0,C.byref(tu))==0
            severe=0
            for i in range(self.getNumDiagnostics(tu)):
                d=self.getDiagnostic(tu,i);severe+=self.getDiagnosticSeverity(d)>=3;self.disposeDiagnostic(d)
            result=[];errors=[]
            @self.visit_cb
            def look(c,parent,unused):
                try:
                    if c.kind==103: # CXCursor_CallExpr, not a textual name lookup
                        target=self.getCursorReferenced(c)
                        if target.kind==21 and self.string(self.getCursorSpelling(target))=='log':
                            call=self.loc(c);dest=self.loc(target);assert call[0]==dest[0]==str(path)
                            result.append((call[1:],dest[1:],bool(self.CXXMethod_isStatic(target))))
                except Exception as x:errors.append(str(x))
                return 2
            self.visitChildren(self.getTranslationUnitCursor(tu),look,None);assert not errors,errors
            return severe,result
        finally:
            if tu:self.disposeTranslationUnit(tu)
            self.disposeIndex(idx)
def measure(up,cli,probe):
    clang=Frontend();source=check.run('git','-C',up,'show',check.PIN+':__tests__/resolution.test.ts')
    projects=json.loads(check.run('node',check.H/'cpp-fixtures.cjs',up,input=source));obs=[]
    with tempfile.TemporaryDirectory() as td:
        w=Path(td)
        for k,raw in projects.items():
            repo=w/('r'+k);db=w/(k+'.db');repo.mkdir()
            for p,s in raw.items():f=repo/p;f.parent.mkdir();f.write_text(s)
            for label,stored in [('literal-unlinked',raw),('distinct-class-names',{p:s.replace('Logger','Local'+p[0].upper()) for p,s in raw.items()}),('private-control',{p:s.replace('public:','private:') for p,s in raw.items()}),('restored',raw)]:
                for p,s in stored.items():(repo/p).write_text(s)
                for p,s in stored.items():
                    path=repo/p;errors,refs=clang.inspect(path);good=label!='private-control';assert (not errors)==good,(k,p,label,errors)
                    c='use'+p[0].upper();ty=('Local'+p[0].upper()) if label=='distinct-class-names' else 'Logger'
                    native=check.graph(cli,probe,db,repo,p,s,{c:ty+'::log' if good else None},qualifier=None)
                    if good:
                        assert len(refs)==1 and (native[c][0][2],native[c][0][3])==refs[0][0] and refs[0][2]==(k=='1716'),(refs,native)
                        with sqlite3.connect(f'{db.as_uri()}?mode=ro',uri=True) as conn:
                            coords=conn.execute("SELECT start_line,json_extract(data,'$.startColumn') FROM node WHERE repo=? AND path=? AND qname=? AND kind=?",('r',p,ty+'::log','method')).fetchall()
                        assert coords==[refs[0][1]],(k,p,refs,coords)
                    obs.append(dict(line=int(k),file=p,case=label,source_sha256=hashlib.sha256(s.encode()).hexdigest(),errors=errors,observed_frontend_target=refs if good else None,public=native))
                if label=='distinct-class-names':
                    # Relocatable linkage of the corrected, distinct class definitions only.
                    objs=[]
                    for i,p in enumerate(stored):
                        obj=w/(k+str(i)+'.o');check.run('g++','-std=c++17','-c',repo/p,'-o',obj);objs.append(obj)
                    check.run('g++','-r',*objs,'-o',w/(k+'.o'))
    return dict(upstream=check.PIN,source_sha256=hashlib.sha256(source.encode()).hexdigest(),cli_sha256=check.digest(cli),sdk_sha256=check.digest(probe),frontend=clang.string(clang.getClangVersion()),gcc=check.run('g++','-dumpfullversion').strip(),scope='Each literal is checked per translation unit; distinct definitions are intentionally NOT presented as compliant with the whole-program ODR.',rows=obs)
if __name__=='__main__':
    p=argparse.ArgumentParser()
    for k in ('upstream','binary','probe','output'):p.add_argument(k,type=Path)
    a=p.parse_args();d=measure(a.upstream.resolve(),a.binary.resolve(),a.probe.resolve());a.output.write_text(json.dumps(d,indent=2)+'\n');print(len(d['rows']),'TU observations')
