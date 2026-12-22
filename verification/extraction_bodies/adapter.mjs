// Verification transport only. Reject unavailable APIs rather than returning defaults.
import { execFileSync } from 'node:child_process';
const unsupported = () => { throw new Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION'); };
function probe(input) {
  try {
    return JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY, [],
      { input:JSON.stringify(input), encoding:'utf8', timeout:10_000, maxBuffer:16*1024*1024 }));
  } catch (e) { throw new Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: ' + e.message); }
}
export function detectLanguage(path,source='',overrides) {
  if (overrides !== undefined) unsupported();
  return probe({op:'detect',path,source}).language ?? 'unknown';
}
export const isSourceFile = (file) => detectLanguage(file) !== 'unknown';
export function extractFromSource(path,source,language,frameworkNames) {
  if (frameworkNames !== undefined) unsupported();
  const r = probe({op:'extract',path,source,language});
  if (r.nativeExtractionError) throw new Error('NativeExtractionError: ' + r.nativeExtractionError);
  const f=r.facts;
  // No synthesized rows, coordinates or true/false flags. Do not equate errors
  // with empty output. Absence of optional JS fields is the native null Option.
  const nodes=f.nodes.map(({metadata,...fields}) => ({...metadata,...Object.fromEntries(
    Object.entries(fields).filter(([,v])=>v!==null))}));
  return {nodes,edges:f.edges,unresolvedReferences:f.references};
}
// Native grammars are statically linked; actually invoke the parser once to verify readiness.
export async function initGrammars() {
  const r=probe({op:'extract',path:'bootstrap.ts',source:'export const ready = 1;'});
  if (!r.facts?.nodes?.length) throw new Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: native grammar unavailable');
}
export const loadAllGrammars = initGrammars;
export {unsupported as scanDirectory, unsupported as buildDefaultIgnore, unsupported as discoverEmbeddedRepoRoots,
        unsupported as buildScopeIgnore, unsupported as isLanguageSupported, unsupported as getSupportedLanguages,
        unsupported as CodeGraph, unsupported as normalizePath, unsupported as stripCppTemplateArgs,
        unsupported as blankCppExportMacros, unsupported as blankCppInlineMacros, unsupported as blankMetalAttributes,
        unsupported as blankCudaConstructs, unsupported as blankCppAnnotationMacroCalls, unsupported as blankCppApiPrefixMacros,
        unsupported as blankCppInlineAnnotationMacros, unsupported as blankCLeadingAttrMacros, unsupported as recoverMangledCppName};
