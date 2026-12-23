// Verification transport: ONLY the native arm is replaced. The other arm is
// the pinned checkout's real WASM extractor and is never the Rust probe.
import {collect} from './projection.mjs';
import {execFileSync} from 'node:child_process';
export {resetKernelForTests} from './src/extraction/kernel/loader';
export function tryKernelExtract(path,source,language) {
  let payload;
  try {payload=JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,[],{input:JSON.stringify({op:'extract',path,source,language}),encoding:'utf8',timeout:15000,maxBuffer:40*1024*1024}));}
  catch(e){throw Error('TRANSPORT_FAILURE '+String(e).slice(0,200));}
  if(payload.nativeExtractionError){if(!payload.nativeExtractionError.startsWith('cannot extract file:')) throw Error('TRANSPORT_FAILURE unexpected native contract failure'); collect(path,source,language,null);return null;}
  const f=payload.facts, strip=x=>Object.fromEntries(Object.entries(x).filter(([,v])=>v!==null));
  // Lossless flattening for upstream spelling. Explicit provenance, empty
  // candidate arrays and any other non-null Rust data are retained.
  const result={nodes:f.nodes.map(({metadata,...n})=>({...metadata,...strip(n)})),edges:f.edges.map(strip),unresolvedReferences:f.references.map(strip),errors:f.diagnostics};
  collect(path,source,language,result);return result;
}
