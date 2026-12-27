// Only literal fixture projections licensed by cpp_import_catalog_audit.cjs.
// The finite original predicate is consulted; the native search owns selection.
import {execFileSync} from 'node:child_process';
const deny=()=>{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: unselected C/C++ include catalog source API');};
function need(ok){if(!ok)deny()}
function logical(value){
  need(typeof value==='string'&&value.length<=1024&&value.split('/').every(p=>/^[A-Za-z0-9_.-]+$/.test(p)&&p!=='.'&&p!=='..'));
  return value;
}
function language(value){need(value==='c'||value==='cpp');return value}
function inventory(value,max){
  need(Array.isArray(value)&&value.length<=max&&new Set(value).size===value.length);
  return value.map(logical);
}
function probe(req) {
  try {
    return JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,[],{input:JSON.stringify(req),encoding:'utf8',timeout:10000,maxBuffer:16*1024*1024}));
  } catch(e) {throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: actual C/C++ include catalog failed: '+e.message);}
}
export function resolveImportPath(spelling,file,lang,ctx){
  logical(spelling);logical(file);language(lang);
  const roster=inventory(ctx.getAllFiles(),256),dirs=inventory(ctx.getCppIncludeDirs?.()??[],64);
  const files=[];
  for(const candidate of roster){
    const present=ctx.fileExists(candidate);
    need(typeof present==='boolean');
    if(present)files.push(candidate);
    else need(candidate===file); // listing the translation unit does not make it an admitted header
  }
  // The lexical audit establishes a singleton equality predicate or constant
  // false with complete finite positive inventory. Never admit universal true.
  need(files.length<=1&&!files.includes(file)&&ctx.fileExists(file)===false);
  if(!roster.includes(spelling))need(ctx.fileExists(spelling)===false);
  return probe({op:'cppSelect',file,spelling,language:lang,files,dirs});
}
export function extractImportMappings(file,source,lang){
  logical(file);language(lang);
  need(typeof source==='string'&&Buffer.byteLength(source,'utf8')<=1024*1024);
  return probe({op:'cppMappings',file,language:lang,source});
}
// Original selected group resets a resolver cache. Each native invocation is
// an isolated process with only the supplied in-memory inventory; none exists.
export function clearCppIncludeDirCache(){need(arguments.length===0)}
export class CodeGraph {constructor(){deny();} static init(){deny();} static initSync(){deny();}}
export {CodeGraph as default};
export const Node=deny,UnresolvedReference=deny,ReferenceResolver=deny,createResolver=deny,ResolutionContext=deny,
  matchReference=deny,resolveMethodOnType=deny,matchByQualifiedName=deny,preferCallSiteFile=deny,matchMethodCall=deny,
  loadCppIncludeDirs=deny,resolveJvmImport=deny,isPhpIncludePathRef=deny,UnresolvedRef=deny,
  detectFrameworks=deny,getAllFrameworkResolvers=deny,QueryBuilder=deny,DatabaseConnection=deny;
