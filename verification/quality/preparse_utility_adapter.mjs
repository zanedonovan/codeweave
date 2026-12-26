// Actual portable example, no upstream source fallback or grammar cache emulation.
import {execFileSync} from 'node:child_process';
const deny=()=>{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: unselected preparse utility API');};
function sdk(request){
    try{return JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,[],{input:JSON.stringify(request),encoding:'utf8',timeout:10000,maxBuffer:16*1024*1024}));}
    catch(e){throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+e.message);}
}
export function extractFromSource(path,source,language,frameworkNames){
    if(frameworkNames!==undefined)deny();
    const r=sdk({op:'extract',path,source,language});
    if(r.nativeExtractionError)throw Error('NativeExtractionError: '+r.nativeExtractionError);
    const f=r.facts;
    if(!f||!Array.isArray(f.nodes)||!Array.isArray(f.edges)||!Array.isArray(f.references)||!Array.isArray(f.diagnostics))deny();
    return {nodes:f.nodes.map(({metadata,...fields})=>({...metadata,...Object.fromEntries(Object.entries(fields).filter(([,v])=>v!==null))})),edges:f.edges,unresolvedReferences:f.references,errors:f.diagnostics};
}
export function getSupportedLanguages(){
    const a=sdk({op:'language-modes'});
    if(!Array.isArray(a)||!a.every(x=>typeof x==='string')||new Set(a).size!==a.length)deny();
    return a;
}
export const isLanguageSupported=language=>getSupportedLanguages().includes(language);
export function detectLanguage(path,source='',overrides){if(overrides!==undefined)deny();return sdk({op:'detect',path,source}).language??'unknown';}
export const isSourceFile=file=>detectLanguage(file)!=='unknown';
export async function initGrammars(){
    const r=extractFromSource('bootstrap.ts','export const ready=1;','typescript');
    if(!r.nodes.some(n=>n.name==='ready'))deny();
}
export const loadAllGrammars=initGrammars;
const normalize=rule=>source=>sdk({op:'normalize-c-family',rule,source});
export const blankCppExportMacros=normalize('CppClassExport'),blankCppInlineMacros=normalize('CppInline'),blankMetalAttributes=normalize('MetalAttributes'),blankCudaConstructs=normalize('CudaConstructs'),blankCppAnnotationMacroCalls=normalize('CppReflection'),blankCppApiPrefixMacros=normalize('CppMemberExport'),blankCppInlineAnnotationMacros=normalize('CppInlineAnnotation'),blankCLeadingAttrMacros=normalize('CLeadingAttribute'),recoverMangledCppName=normalize('recover-name'),stripCppTemplateArgs=normalize('strip-template');
export const blankCCplusplusGuardBodies=normalize('CplusplusGuard'),blankLoneMacroLines=normalize('LoneMacroLine'),blankCStatementMacroCalls=normalize('CStatementMacro'),blankCTrailingParamAttrMacros=normalize('CTrailingParameter'),blankCKernelAnnotations=normalize('CKernelAnnotation'),blankCParameterizedAnnotationMacros=normalize('CParameterizedAnnotation'),blankCTypeKeywordArgs=normalize('CTypeKeywordArguments'),blankCFileScopePrefixedDeclMacros=normalize('CScopedDeclaration'),rewriteCPrefixedDeclMacroInitializers=normalize('CInitializedDeclaration'),blankCVaArgQualifiedTypeArgs=normalize('CVaArgType'),blankCNamedVariadicDefineDots=normalize('CNamedVariadic'),blankCSandwichedAnnotations=normalize('CSandwichedAnnotation'),blankCAutoInference=normalize('CAutoInference');
export {deny as scanDirectory,deny as buildDefaultIgnore,deny as discoverEmbeddedRepoRoots,deny as buildScopeIgnore,deny as CodeGraph,deny as normalizePath,deny as Node};
