// Dev-only: derive examples from the pinned original, never from Rust.
const fs=require("node:fs"),path=require("node:path");
const root=path.resolve(process.argv[2]),out=process.argv[3];
const {cExtractor,cppExtractor}=require(path.join(root,"dist/extraction/languages/c-cpp.js"));
const {csharpExtractor}=require(path.join(root,"dist/extraction/languages/csharp.js"));
const {vbnetExtractor}=require(path.join(root,"dist/extraction/languages/vbnet.js"));
const {cobolExtractor}=require(path.join(root,"dist/extraction/languages/cobol.js"));
const sourceCases=[
 ["guard-crlf","c","api.h",'#if defined(__cplusplus)\r\nextern "C" { /* 💡 */\r\n#endif\r\nint api(void);\r\n#ifdef __cplusplus\r\n}\r\n#endif\r\n'],
 ["guard-too-long","c","api.h",'#ifdef __cplusplus\n'+'// marker\n'.repeat(41)+'#endif\n'],
 ["guard-nested","c","api.h",'#ifdef __cplusplus\n#define INNER 2\n#else\nint keep;\n#endif\n'],
 ["variadic","c","api.c",'#define MESSAGE(args...) f(args)\n#define LIMIT 20\nint varargs(int, ...);\n'],
 ["vaarg-type","c","api.c",'int f(void) {return va_arg(list, struct item *);}\n'],
 ["scoped-type","c","api.c",'void f(void) { use(value, struct ctx *, nested(x)); }\n'],
 ["decl-brace-init","c","api.c","static DEFINE_PER_CPU(int, ledger) = {\n 0\n};\n"],
 ["decl-init","c","api.c",'static DEFINE_PER_CPU(int, ledger) = 5;\n'],
 ["attrs-decl","c","api.c",'static noinline int f(int x) { return x; }\n'],
 ["cpp-visibility","cpp","api.cpp",'class DLL_API View { int id; };\n'],
 ["cuda-qualifiers","cpp","kern.cu",'__global__ void sum(int *x) {x[0]++;}\nvoid run() { sum<<<grid, block>>>(out); }\n'],
 ["metal-attrs","cpp","frag.metal",'fragment float shade(float x [[stage_in]]) { return x; }\n'],
 ["preserve-strings","cpp","notes.cpp",'const char *v = "class DLL_API marker";\n// __global__ is a note\n'],
 ["csharp-directives","csharp","A.cs",'#if DEBUG\nclass A {}\n#else\nclass B {}\n#endif\n'],
 ["vb-eof","vbnet","a.vb",'Module M\r\nEnd Module'],
 ["sql-free","cobol","p.cob",'IDENTIFICATION DIVISION.\nPROGRAM-ID. A.\nPROCEDURE DIVISION.\nEXEC SQL INCLUDE SQLCA END-EXEC\n'],
 ["sql-fixed","cobol","p.cbl",'000100 IDENTIFICATION DIVISION.\r\n000200 EXEC SQL INCLUDE SQLA END-EXEC   note\r\n000300 EXEC SQL INCLUDE SQLB END-EXEC.\r\n'],
];
const ex={c:cExtractor,cpp:cppExtractor,csharp:csharpExtractor,vbnet:vbnetExtractor,cobol:cobolExtractor};
fs.writeFileSync(out,JSON.stringify(sourceCases.map(([name,lang,path,source])=>({name,lang,path,source,expected:ex[lang].preParse(source,path)})),null,2)+"\n");
