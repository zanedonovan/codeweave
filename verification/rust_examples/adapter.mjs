// The selected bodies use CodeGraph, getFileDependents, and the original suite-wide
// grammar bootstrap (not an assertion). No mock successful operation for other bodies.
export {CodeGraph} from './graph.mjs';
import {createRequire} from 'node:module';
import path from 'node:path'; import fs from 'node:fs';
const require=createRequire(import.meta.url);
export const {initGrammars,loadAllGrammars}=require(path.resolve(fs.realpathSync('src'),'../dist/extraction/grammars.js'));
const unused=()=>{throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION')};
export {unused as extractFromSource, unused as scanDirectory, unused as buildDefaultIgnore,
unused as discoverEmbeddedRepoRoots, unused as buildScopeIgnore, unused as detectLanguage,
unused as isLanguageSupported, unused as getSupportedLanguages, unused as isSourceFile,
unused as stripCppTemplateArgs, unused as blankCppExportMacros, unused as blankCppInlineMacros,
unused as blankMetalAttributes, unused as blankCudaConstructs, unused as blankCppAnnotationMacroCalls,
unused as blankCppApiPrefixMacros, unused as blankCLeadingAttrMacros, unused as recoverMangledCppName,
unused as normalizePath};
