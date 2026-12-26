// Explicit fixture data only. No filesystem discovery, resolution fallback or private graph APIs.
import {execFileSync} from 'node:child_process';
const deny=()=>{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: unselected import catalog source API');};
function need(ok){if(!ok)deny()}
function scalar(value){need(typeof value==='string'&&value.length<=1024);return value}
function probe(req) {
  try {
    return JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,[],{input:JSON.stringify(req),encoding:'utf8',timeout:10000,maxBuffer:16*1024*1024}));
  } catch(e) {throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: actual import catalog failed: '+e.message);}
}
function refData(ref){
  return {language:scalar(ref.language),referenceKind:scalar(ref.referenceKind),referenceName:scalar(ref.referenceName)};
}
export function resolveImportPath(spec,from,lang,ctx){
  // The lexical audit proves the original fileExists callback describes exactly
  // this literal roster; check its affirmative observations, never search disk.
  const files=ctx.getAllFiles();
  need(Array.isArray(files)&&files.length<=256&&new Set(files).size===files.length);
  for(const file of files)need(ctx.fileExists(scalar(file))===true);
  return probe({op:'path',spec:scalar(spec),from:scalar(from),lang:scalar(lang),files});
}
export function extractImportMappings(from,source,lang){
  need(typeof source==='string'&&Buffer.byteLength(source,'utf8')<=1024*1024);
  return probe({op:'mappings',from:scalar(from),source,lang:scalar(lang)});
}
const nodeFields=['id','kind','name','qualifiedName','filePath','language','startLine','endLine','startColumn','endColumn','updatedAt'];
function candidate(node){
  const props=Object.getOwnPropertyDescriptors(node);
  need(Object.getPrototypeOf(node)===Object.prototype&&Reflect.ownKeys(props).length===nodeFields.length
       &&nodeFields.every(k=>Object.hasOwn(props,k)&&Object.hasOwn(props[k],'value')&&props[k].enumerable));
  const result={};
  for(const k of nodeFields.slice(0,6))result[k]=scalar(props[k].value);
  for(const k of nodeFields.slice(6,10)){const v=props[k].value;need(Number.isSafeInteger(v)&&v>=0&&v<=0xffffffff);result[k]=v;}
  // updatedAt is the original JS storage timestamp, not part of the production
  // catalog node projection; no fabricated coordinates or identifiers.
  need(Number.isSafeInteger(props.updatedAt.value)&&props.updatedAt.value>=0);
  return result;
}
export function resolveJvmImport(ref,ctx){
  const r=refData(ref);
  const key=probe({op:'jvmKey',ref:r});
  if(key===null)return null;
  need(typeof key==='string'&&key.length<=1024);
  const rows=ctx.getNodesByQualifiedName(key);
  need(Array.isArray(rows)&&rows.length<=256);
  return probe({op:'jvmMatch',ref:r,candidates:rows.map(candidate)});
}
export class CodeGraph {constructor(){deny();} static init(){deny();} static initSync(){deny();}}
export {CodeGraph as default};
export const Node=deny,UnresolvedReference=deny,ReferenceResolver=deny,createResolver=deny,ResolutionContext=deny,
  matchReference=deny,resolveMethodOnType=deny,matchByQualifiedName=deny,preferCallSiteFile=deny,matchMethodCall=deny,
  loadCppIncludeDirs=deny,clearCppIncludeDirCache=deny,isPhpIncludePathRef=deny,UnresolvedRef=deny,
  detectFrameworks=deny,getAllFrameworkResolvers=deny,QueryBuilder=deny,DatabaseConnection=deny;
