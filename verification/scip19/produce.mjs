// Decode using the actual compiler's locked official SCIP protobuf bindings. No custom wire encoder.
import fs from 'node:fs';import path from 'node:path';import {pathToFileURL} from 'node:url';import {createRequire} from 'node:module';
const [deps,artifact,out,source]=process.argv.slice(2), req=createRequire(path.join(path.resolve(deps),'package.json'));
const {IndexSchema}=await import(pathToFileURL(path.join(path.resolve(deps),'node_modules/@scip-code/scip/dist/scip_pb.js')));
const {fromBinary,toBinary}=await import(pathToFileURL(req.resolve('@bufbuild/protobuf')));
const idx=fromBinary(IndexSchema,fs.readFileSync(artifact)),doc=idx.documents.find(d=>d.relativePath==='store.ts');
const lines=fs.readFileSync(path.join(source,'store.ts'),'utf8').split('\n');
const defs=doc.occurrences.filter(o=>(o.symbolRoles & 1)!==0 && /Store#read\(\)\.$/.test(o.symbol));
if(defs.length!==1)throw Error('missing unique generated function definition');
const def=defs[0],r=def.typedRange?.value,kind=def.typedRange?.case;const range=kind==='singleLineRange'?[r.line,r.startCharacter,r.endCharacter]:def.range;
const [line,at,end]=range;if(lines[line].slice(at,end)!=='read')throw Error('invalid source anchor '+JSON.stringify([range,def]));
const next=lines[line].indexOf('this.read(')+5;if(next<=end||lines[line].slice(next,next+4)!=='read')throw Error('missing explicit negative');
if(kind==='singleLineRange'){r.startCharacter=next;r.endCharacter=next+4}
if(def.range.length){def.range=[line,next,next+4]}
fs.writeFileSync(out,toBinary(IndexSchema,idx));
console.log(JSON.stringify({fullId:def.symbol,line:line+1,validColumn:at,shiftedRecursiveColumn:next,encoding:doc.positionEncoding,documents:idx.documents.length,scope:'One counterfactual modified compiler occurrence; never claim it is emitted by the compiler.'}));
