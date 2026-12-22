export * from './source-core.mjs';
import { execFileSync } from 'node:child_process';
function native(path,source,language) {
  try {
    return JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,[],{input:JSON.stringify({op:'extract',path,source,language}),encoding:'utf8',timeout:10_000,maxBuffer:16*1024*1024}));
  } catch(e) { throw new Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+e.message); }
}
// The original asks for a boolean for one of these explicitly supplied languages,
// not a registry enumeration. Actually exercise the native extractor on empty input.
export function isLanguageSupported(lang) {
  const r=native('probe.'+lang,'',lang);
  if(r.facts) return r.facts.language===lang;
  if(r.nativeExtractionError?.startsWith('no native grammar for '))return false;
  throw new Error('NativeExtractionError: '+r.nativeExtractionError);
}
export function extractFromSource(path,source,language,frameworkNames) {
  if(frameworkNames!==undefined)throw new Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION');
  const r=native(path,source,language);
  if(r.nativeExtractionError)throw new Error('NativeExtractionError: '+r.nativeExtractionError);
  const {nodes,edges,references,diagnostics}=r.facts;
  return {nodes:nodes.map(({metadata,...fields})=>({...metadata,...Object.fromEntries(Object.entries(fields).filter(([,v])=>v!==null))})),
          edges,unresolvedReferences:references,errors:diagnostics};
}
