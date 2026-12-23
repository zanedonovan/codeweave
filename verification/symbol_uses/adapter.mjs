import {execFileSync,spawn} from 'node:child_process';
import {createInterface} from 'node:readline';
const probe=process.env.CODEWEAVE_PORTAL_PROBE;
function pure(input){return JSON.parse(execFileSync(probe,[],{input:JSON.stringify(input)+'\n',timeout:15000})).result}
export const findMatchLines=(lines,q)=>pure({op:'match',lines,q});
export const buildSnippetBlocks=(lines,indices)=>pure({op:'blocks',lines,indices});
export const PAGE_SIZE=10;
async function respond(s,method,arg){
  if(method==='exact')return await s.getNodesByName(arg);
  if(method==='prefix')return await s.getNodesByNamePrefix(arg,30);
  if(method==='alternate')return (await s.searchNodes(arg,{limit:30})).map(x=>x.node);
  if(method==='body'){const [p,m]=arg;const body=(await s.getFileContents([p])).get(p);return body==null?{state:'notStored'}:Buffer.byteLength(body)>m?{state:'overLimit'}:{state:'stored',content:body};}
  if(method==='incoming'){
    const ids=new Set();let truncated=false,remaining=400;
    for(const node of arg){const edges=await s.getIncomingEdges(node.id);truncated||=edges.length>remaining;const part=edges.slice(0,remaining);remaining-=part.length;for(const e of part)ids.add(e.source)}
    const selected=await s.getNodesByIds([...ids]);return [[...selected.values()].map(n=>n.filePath),truncated];
  }
  throw Error('unsupported fake store read');
}
async function call(store,input){
 const child=spawn(probe,[],{stdio:['pipe','pipe','inherit']});
 const timer=setTimeout(()=>child.kill(),10000);
 try{child.stdin.write(JSON.stringify(input)+'\n');for await(const line of createInterface({input:child.stdout})){
    const msg=JSON.parse(line);
    if('result' in msg)return msg.result;
    child.stdin.write(JSON.stringify(await respond(store,msg.request,msg.args))+'\n');
 }}finally{clearTimeout(timer);child.stdin.end();child.kill();}
 throw Error('missing Rust portal result');
}
export const suggestSymbols=(s,q)=>call(s,{op:'suggest',q});
export const searchSymbol=(s,q,opts={})=>call(s,{op:'uses',q,offset:opts.offset??0});
export const getFileForViewer=(s,path,q)=>call(s,{op:'view',path,q});
// Deliberately not claimed: these groups run only on the unmodified original.
export const buildSymbolGraph=()=>{throw Error('not available')};
export const expandCallers=buildSymbolGraph, popularSymbolHint=buildSymbolGraph;
