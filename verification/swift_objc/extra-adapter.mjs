export * from './source-core.mjs';
import {execFileSync} from 'node:child_process';
// Run Codeweave's actual normalization step. For these six test subjects, no
// other dialect pass applies; this does not assert C++ preprocessor equivalence.
export function blankCppInlineMacros(source) {
  try{return JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,[],{input:JSON.stringify({op:'prepare_cpp',source}),encoding:'utf8',timeout:10_000}));}
  catch{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: native normalizer unavailable');}
}
