// Supplementary observations, never a replacement for upstream expect() calls.
// Apply the same two declared storage defaults to each engine independently.
import {createHash} from 'node:crypto';
import {appendFileSync} from 'node:fs';
import {extractFromSource as wasm} from './src/extraction/index';
const sha=s=>createHash('sha256').update(s).digest('hex');
function stable(v) {
  if(Array.isArray(v)) return v.map(stable);
  if(v&&typeof v==='object')return Object.fromEntries(Object.keys(v).sort().filter(k=>v[k]!==undefined).map(k=>[k,stable(v[k])]));
  return v;
}
function tables(x,normalize) {
  return [
    x.nodes.map(({updatedAt:_,...row})=>row),
    x.edges.map(e=>!normalize||e.provenance?e:{...e,provenance:'tree-sitter'}),
    x.unresolvedReferences.map(r=>!normalize||r.candidates?r:{...r,candidates:[]})
  ].map(rows=>rows.map(r=>JSON.stringify(stable(r))).sort());
}
export function collect(path,source,language,rust) {
  const prior=process.env.SPANNERCG_KERNEL;
  let ref;
  try {process.env.SPANNERCG_KERNEL='0';ref=wasm(path,source,language);}
  finally{if(prior===undefined)delete process.env.SPANNERCG_KERNEL;else process.env.SPANNERCG_KERNEL=prior;}
  const record={path,language,input_sha256:sha(source),wasm_rows:[ref.nodes.length,ref.edges.length,ref.unresolvedReferences.length],rust_rows:rust&&[rust.nodes.length,rust.edges.length,rust.unresolvedReferences.length]};
  for(const policy of ['raw_fields','two_storage_defaults']){
    const left=tables(ref,policy==='two_storage_defaults').map(x=>sha(JSON.stringify(x)));
    const right=rust&&tables(rust,policy==='two_storage_defaults').map(x=>sha(JSON.stringify(x)));
    record[policy]={wasm:left,rust:right,equal:right!==null&&left.every((h,i)=>h===right[i])};
  }
  appendFileSync(process.env.QA_FACTS,JSON.stringify(record)+'\n');
}
