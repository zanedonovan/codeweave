// Only alter the actual compiler's one definition occurrence. The separate
// counterfactual artifact is never represented as genuine producer output.
import fs from 'node:fs';
import path from 'node:path';
import {pathToFileURL} from 'node:url';
import {createRequire} from 'node:module';
const [deps,artifact,out,source]=process.argv.slice(2);
const req=createRequire(path.join(path.resolve(deps),'package.json'));
const {IndexSchema}=await import(pathToFileURL(path.join(path.resolve(deps),'node_modules/@scip-code/scip/dist/scip_pb.js')));
const {fromBinary,toBinary}=await import(pathToFileURL(req.resolve('@bufbuild/protobuf')));
const bytes=fs.readFileSync(artifact);
const idx=fromBinary(IndexSchema,bytes), doc=idx.documents.find(d=>d.relativePath==='ledger.go');
if(!doc) throw Error('missing genuine ledger document');
function range(o) {
  if(o.typedRange?.case==='singleLineRange') {
    const r=o.typedRange.value;
    return [r.line,r.startCharacter,r.endCharacter];
  }
  if(o.range.length===3)return o.range;
  if(o.range.length===4 && o.range[0]===o.range[2])return [o.range[0],o.range[1],o.range[3]];
  return null;
}
const lines=fs.readFileSync(path.join(source,'ledger.go'),'utf8').split('\n');
const row=lines.findIndex(l=>l.startsWith('func (w Wallet) Pay('));
if(row<0) throw Error('missing exact literal Wallet method');
const line=lines[row];
if(!/^[\x00-\x7f]*$/.test(line)) throw Error('expected ASCII line for unit-independent tamper');
const name='Pay', start=line.indexOf(name), target=line.indexOf(name,start+name.length);
if(start<0||target<=start)throw Error('wrong literal source');
const equal=(r,s)=>r?.length===s.length && r.every((v,i)=>v===s[i]);
const defs=doc.occurrences.filter(o=>(o.symbolRoles & 1)!==0 && equal(range(o),[row,start,start+name.length]));
if(defs.length!==1)throw Error('missing one genuine definition');
const def=defs[0];
if(!def.symbol.endsWith('/Wallet#Pay().'))throw Error('wrong receiver symbol');
const recursive=doc.occurrences.filter(o=>(o.symbolRoles&1)===0 && o.symbol===def.symbol && equal(range(o),[row,target,target+name.length]));
if(recursive.length!==1)throw Error('missing one genuine recursive occurrence');
const baseline=toBinary(IndexSchema,idx);
const saved=[...def.range];
const typed=def.typedRange?.case==='singleLineRange'?def.typedRange.value:null;
const savedTyped=typed?[typed.startCharacter,typed.endCharacter]:null;
if(typed){typed.startCharacter=target;typed.endCharacter=target+name.length;}
if(def.range.length===3)def.range=[row,target,target+name.length];
if(def.range.length===4)def.range=[row,target,row,target+name.length];
const changed=toBinary(IndexSchema,idx);
const decoded=fromBinary(IndexSchema,changed);
const after=decoded.documents.find(d=>d.relativePath==='ledger.go').occurrences.filter(o=>(o.symbolRoles&1)!==0 && o.symbol===def.symbol);
if(after.length!==1||!equal(range(after[0]),[row,target,target+name.length]))throw Error('counterfactual modification not retained');
def.range=saved;
if(typed){typed.startCharacter=savedTyped[0];typed.endCharacter=savedTyped[1];}
if(!Buffer.from(toBinary(IndexSchema,idx)).equals(Buffer.from(baseline)))throw Error('unexpected other changes');
fs.writeFileSync(out,changed);
console.log(JSON.stringify({fullRawSymbol:def.symbol,line:row+1,originalColumn:start,alteredRecursiveColumn:target,encoding:doc.positionEncoding,documents:idx.documents.map(d=>({path:d.relativePath,encoding:d.positionEncoding,occurrences:d.occurrences.length})),scope:'A distinct deliberately shifted range on one genuine definition; all other decoded producer fields preserved.'}));
