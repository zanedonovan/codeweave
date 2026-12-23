"""libclang's actual use/declaration USRs and C++ specialization identities."""
from pathlib import Path
import ctypes as C,sys,importlib.util,os
from contextlib import contextmanager
lib=Path(__file__).resolve().parents[1]/"local_php_scala"
@contextmanager
def imports():
    prev = sys.modules.pop("check",None)
    sys.path.insert(0,str(lib))
    try:yield
    finally:
        sys.path.pop(0)
        if prev is not None:sys.modules["check"]=prev
with imports():
    spec=importlib.util.spec_from_file_location('cpp_tu_imports22',lib/'translation_units.py')
    shared=importlib.util.module_from_spec(spec);spec.loader.exec_module(shared)

class Frontend(shared.Frontend):
    def __init__(self):
        super().__init__()
        for name, result in [('getCursorUSR',shared.String),('getSpecializedCursorTemplate',shared.Cursor)]:
            m=getattr(self.dll,'clang_'+name);m.restype=result;m.argtypes=[shared.Cursor];setattr(self,name,m)
    def xrefs(self,p):
        idx=self.createIndex(0,0);tu=C.c_void_p()
        try:
            a=(C.c_char_p*2)(b'-xc++',b'-std=c++17')
            assert self.parseTranslationUnit2(idx,os.fsencode(p),a,2,None,0,0,C.byref(tu))==0
            diag=[]
            for i in range(self.getNumDiagnostics(tu)):
                d=self.getDiagnostic(tu,i);diag.append(self.getDiagnosticSeverity(d));self.disposeDiagnostic(d)
            rows=[];exceptions=[]
            @self.visit_cb
            def look(c,parent,ctx):
                try:
                    if c.kind==103: # CallExpr at the direct C++ call site
                        d=self.getCursorReferenced(c)
                        if d.kind==21 and self.string(self.getCursorSpelling(d))=='Apply':
                            rows.append(['call',Path(self.loc(c)[0]).name,self.loc(c)[1],self.string(self.getCursorUSR(d)),bool(self.CXXMethod_isStatic(d))])
                    elif c.kind==21 and self.string(self.getCursorSpelling(c))=='Apply':
                        rows.append(['method',Path(self.loc(c)[0]).name,self.loc(c)[1],self.string(self.getCursorUSR(c))])
                    elif c.kind==44: # CXXBaseSpecifier
                        decl=self.getCursorReferenced(c);tmpl=self.getSpecializedCursorTemplate(decl)
                        target=tmpl if self.string(self.getCursorUSR(tmpl)) else decl
                        rows.append(['base',self.string(self.getCursorSpelling(parent)),self.string(self.getCursorSpelling(target)),self.string(self.getCursorUSR(target))])
                except Exception as e:exceptions.append(str(e))
                return 2
            self.visitChildren(self.getTranslationUnitCursor(tu),look,None);assert not exceptions,exceptions
            return dict(errors=sum(x>=3 for x in diag),rows=rows)
        finally:
            if tu:self.disposeTranslationUnit(tu)
            self.disposeIndex(idx)
