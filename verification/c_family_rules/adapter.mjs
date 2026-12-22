export * from './source-core.mjs';
import {execFileSync} from 'node:child_process';
function send(req) {
 try {return JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,[],{input:JSON.stringify(req),encoding:'utf8',timeout:10000,maxBuffer:16*1024*1024,stdio:['pipe','pipe','pipe']}));}
 catch(e) {if(String(e.stderr).includes('unexpected probe operation'))throw Error('Missing isolated normalizer in frozen SDK');throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+String(e.stderr));}
}
export function extractFromSource(path,source,language) {
 const v=send({op:'extract',path,source,language});
 if(v.nativeExtractionError)throw Error('NativeExtractionError: '+v.nativeExtractionError);
 const {nodes,edges,references,diagnostics}=v.facts;return {nodes:nodes.map(({metadata,...fields})=>({...metadata,...Object.fromEntries(Object.entries(fields).filter(([,v])=>v!==null))})),edges,unresolvedReferences:references,errors:diagnostics};
}
const rule=key=>source=>send({op:'normalize',path:'',key,source});
export const blankCppExportMacros=rule('CppClassExport'),blankCppApiPrefixMacros=rule('CppMemberExport'),blankCppAnnotationMacroCalls=rule('CppReflection'),blankCppInlineAnnotationMacros=rule('CppInlineAnnotation'),blankLoneMacroLines=rule('LoneMacroLine'),blankCLeadingAttrMacros=rule('CLeadingAttribute'),blankCCplusplusGuardBodies=rule('CplusplusGuard'),blankCStatementMacroCalls=rule('CStatementMacro'),blankCTrailingParamAttrMacros=rule('CTrailingParameter'),blankCKernelAnnotations=rule('CKernelAnnotation'),blankCParameterizedAnnotationMacros=rule('CParameterizedAnnotation'),blankCTypeKeywordArgs=rule('CTypeKeywordArguments'),blankCFileScopePrefixedDeclMacros=rule('CScopedDeclaration'),rewriteCPrefixedDeclMacroInitializers=rule('CInitializedDeclaration'),blankCVaArgQualifiedTypeArgs=rule('CVaArgType'),blankCNamedVariadicDefineDots=rule('CNamedVariadic'),blankCSandwichedAnnotations=rule('CSandwichedAnnotation'),blankCAutoInference=rule('CAutoInference'),stripCppTemplateArgs=rule('strip-template'),recoverMangledCppName=rule('recover-name');
