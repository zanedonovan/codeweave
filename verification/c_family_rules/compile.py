#!/usr/bin/env python3
"""Check literal source from the separate historic vendor group and explicit enriched controls.
Never execute/link it; no project paths, plugin options, shell or include lookup.
"""
import argparse,hashlib,json,re,subprocess
from pathlib import Path
H=Path(__file__).resolve().parent
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
def digest(b):return hashlib.sha256(b).hexdigest()
def run(up,probe):
 b=subprocess.check_output(['git','-C',up,'show',PIN+':__tests__/extraction.test.ts']);t=b.decode().splitlines();group=t[3978:3990]
 assert 'common third-party inline macros' in group[0]
 samples=[(ln,m[1],m[2]) for ln,l in enumerate(group,3979) if (m:=re.search(r"expect\(infoOf\('([^'\\]+)'\).*?toContain\('([^']+)'\);",l))]
 assert len(samples)==7
 prefix='using size_t=decltype(sizeof(0)); using char_t=char; using wchar_type=wchar_t; namespace std {struct string {};}; struct String {}; struct Vector2 {};struct MyType {};struct result_type {}; struct Return{template<class T>operator T() const;}; template<class... A>Return H(A...);\n'
 defines=''.join('#define '+s+'\n' for s in ['PUGI__FN','PUGI__FN_NO_INLINE','PUGIXML_FUNCTION','_FORCE_INLINE_','_ALWAYS_INLINE_','BOOST_FORCEINLINE','ALWAYS_INLINE'])
 def comp(language,src):
    c,args=('g++',['-std=c++20','-nostdinc++']) if language=='c++' else ('gcc',['-std=c17'])
    p=subprocess.run([c,*args,'-pedantic-errors','-nostdinc','-fsyntax-only','-x',language,'-'],input=src.encode(),capture_output=True,timeout=12);return p.returncode==0
 def inspect(path,src,lang):
    v=json.loads(subprocess.check_output([probe],input=json.dumps(dict(op='extract',path=path,source=src,language=lang)).encode(),timeout=12))
    return dict(abstained='nativeExtractionError' in v,names=[n['name'] for n in v.get('facts',{}).get('nodes',[]) if n['kind'] in ('method','function')])
 rows=[]
 for ln,src,name in samples:
    # Form exactly the literal plus explicit dependency/type prelude, not fake vendor runtime.
    text=prefix+defines+src+'\n';ok=comp('c++',text)
    qualified=src.split('{',1)[0].rstrip().endswith(' const')
    assert ok == (not qualified),(ln,src,ok)
    given=inspect('literal.cpp',src,'cpp')
    control=prefix+defines+'struct Fixture {\n'+src+'\n};\n'; scoped=inspect('control.cpp','struct Fixture {\n'+src+'\n};\n','cpp')
    assert comp('c++',control),(ln,src)
    assert name in scoped['names'],(ln,scoped)
    rows.append(dict(line=ln,expected_name=name,literal_sha256=digest(src.encode()),literal_graph_found=name in given['names'],literal_graph_abstained=given['abstained'],defined_free_compiles=ok,defined_class_compiles=True,wrapped_graph_found=True))
 assert sum(not r['defined_free_compiles'] for r in rows)==1
 ctest="""#define SEC_ATTR __attribute__((unused))
typedef unsigned int COUNT;
SEC_ATTR COUNT* next_value(void) { return 0; }
"""
 assert comp('c',ctest) and 'next_value' in inspect('field.c',ctest,'c')['names']
 assert not comp('c',ctest.replace('#define SEC_ATTR __attribute__((unused))\n',''))
 classes='#define API\nclass FOO final {public: int value;}; struct Base {}; struct BAR final: Base {}; class API Named final {};'
 assert comp('c++',classes)
 assert comp('c','typedef int T; struct Item{int x;}; void inspect(const T UNUSED, struct Item MAYBE_UNUSED);')
 wrong='struct Bad { int value( ; };' 
 assert not comp('c++',wrong) and inspect('bad.cpp',wrong,'cpp')['abstained']
 return {'scope':'authored GCC/G++ syntax-only, no project, no runtime, no vendor/ABI proof; literal graph extraction does NOT receive the compiler prelude','pin':PIN,'source_sha256':digest(b),'runner_sha256':digest(Path(__file__).read_bytes()),'probe_sha256':digest(probe.read_bytes()),'compilers':{c:subprocess.check_output([c,'-dumpfullversion']).decode().strip() for c in ('g++','gcc')},'historic_3979':rows,'ordinary_final_classes_compile':True,'declared_type_pointer':True,'undefined_attribute_compiler_fails':True,'malformed_file_graph_refuses':True}
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('probe',type=Path);p.add_argument('output',type=Path);a=p.parse_args();d=run(a.upstream.resolve(),a.probe.resolve());a.output.write_text(json.dumps(d,indent=2)+'\n');print(len(d['historic_3979']),'literal compiler and enriched scope pairs')
