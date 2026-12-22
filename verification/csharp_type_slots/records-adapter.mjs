// Shape transport only: the pinned body receives actual extract_raw nodes and LocalGraph dependents.
export {CodeGraph} from './graph.mjs';
import {execFileSync} from 'node:child_process';
import fs from 'node:fs'; import path from 'node:path'; import {createRequire} from 'node:module';
const require=createRequire(import.meta.url);
export const {initGrammars,loadAllGrammars}=require(path.resolve(fs.realpathSync('src'),'../dist/extraction/grammars.js'));
export function extractFromSource(path,source,language) {
    const r=JSON.parse(execFileSync(process.env.CSHARP_EXTRACT_PROBE,[],{input:JSON.stringify({op:'extract',path,source,language}),encoding:'utf8'}));
    if(!r.facts)throw Error('native extractor did not return facts');
    return r.facts;
}
const unused=()=>{throw Error('UNSUPPORTED_NATIVE_OPERATION')};
export {unused as scanDirectory, unused as buildDefaultIgnore, unused as discoverEmbeddedRepoRoots, unused as buildScopeIgnore, unused as detectLanguage, unused as isLanguageSupported, unused as getSupportedLanguages, unused as isSourceFile, unused as stripCppTemplateArgs, unused as blankCppExportMacros, unused as blankCppInlineMacros, unused as blankMetalAttributes, unused as blankCudaConstructs, unused as blankCppAnnotationMacroCalls, unused as blankCppApiPrefixMacros, unused as blankCLeadingAttrMacros, unused as recoverMangledCppName, unused as normalizePath};
