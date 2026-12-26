// Narrow facade for the directory scope original. No upstream source imports or parser fallback.
import {fixtureRoot,invoke,pathValue,PrivateIndex,requireFact,transport} from './checkout-cli.mjs';
function unsupported(){throw Error('UNSUPPORTED_CHECKOUT_DIRECTORY_EXPORT')}
export class CodeGraph{constructor(){unsupported()} static init(){unsupported()} static initSync(){unsupported()}}
export default CodeGraph;
export const extractFromSource=unsupported,detectLanguage=unsupported,isLanguageSupported=unsupported,
 getSupportedLanguages=unsupported,isSourceFile=unsupported,stripCppTemplateArgs=unsupported,
 blankCppExportMacros=unsupported,blankCppInlineMacros=unsupported,blankMetalAttributes=unsupported,
 blankCudaConstructs=unsupported,blankCppAnnotationMacroCalls=unsupported,blankCppApiPrefixMacros=unsupported,
 blankCppInlineAnnotationMacros=unsupported,blankCLeadingAttrMacros=unsupported,recoverMangledCppName=unsupported,normalizePath=unsupported;
// The original top-level beforeAll only warms upstream WASM grammars. The native
// CLI uses its own pinned parsers; this no-op is permitted solely by that audited hook.
export function initGrammars(){}
export function loadAllGrammars(){}
export function scanDirectory(project){
 return transport(()=>{
  const index=new PrivateIndex(project);
  try{index.indexAll();return index.files().files.map(f=>f.path)}
  finally{index.destroy()}
 });
}
function scope(project,...args){return invoke(['scope',fixtureRoot(project),...args])}
export function discoverEmbeddedRepoRoots(project){
 return transport(()=>{
  const r=scope(project);requireFact(Array.isArray(r.embeddedRoots)&&r.embeddedRoots.length<=128,'incomplete embedded root roster');
  const seen=new Set();
  for(const p of r.embeddedRoots){pathValue(p);requireFact(!seen.has(p),'duplicate embedded root');seen.add(p)}
  return r.embeddedRoots;
 });
}
export function buildScopeIgnore(project){
 transport(()=>fixtureRoot(project));
 return {ignores(p){return transport(()=>{const r=scope(project,'--path',pathValue(p));requireFact(typeof r.ignored==='boolean','missing scope decision');return r.ignored})}}
}
export const buildDefaultIgnore=buildScopeIgnore;
