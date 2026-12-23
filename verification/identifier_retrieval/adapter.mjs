// Functions are evaluated by the same Rust library the shipped binary uses. MCP
// text is returned verbatim; this adapter does not invent an upstream renderer.
import {spawn,execFileSync} from 'node:child_process'; import {createHash} from 'node:crypto';
import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path'; import {createInterface} from 'node:readline';
const hash=v=>createHash('sha256').update(v).digest('hex');
function hashes(root,rel=''){const out={};for(const e of fs.readdirSync(path.join(root,rel),{withFileTypes:true})){
  const key=rel?rel+'/'+e.name:e.name;if(e.isDirectory())Object.assign(out,hashes(root,key));
  else if(e.isFile())out[key]=hash(fs.readFileSync(path.join(root,key)));else throw Error('unexpected fixture entry');}return out}
const call=(name,value)=>JSON.parse(execFileSync(process.env.LEX_PROBE,[name,value],{encoding:'utf8',timeout:8000}));
export const splitIdentifierSegments=v=>call('segments',v),extractProseCandidates=v=>call('prose',v),normalizeProseWord=v=>call('word',v),segmentLookupVariants=v=>call('variants',v);
export default class Graph {
  static initSync(root){return new Graph(root)}
  constructor(root){this.root=root;this.dir=fs.mkdtempSync(path.join(os.tmpdir(),'lex-db-'));this.args=['--db',path.join(this.dir,'index.sqlite'),'--repo','isolated-project'];}
  indexAll(){this.input=hashes(this.root);execFileSync(process.env.CODEWEAVE_BODY_BINARY,[...this.args,'index',this.root,...(process.env.LEX_MODE==='retained'?['--store-source']:[])],{stdio:['ignore','pipe','pipe'],timeout:45000})}
  destroy(){fs.rmSync(this.dir,{recursive:true,force:true})}
}
export class ToolHandler {
  constructor(graph){this.graph=graph}
  async execute(name,args){
    const p=spawn(process.env.CODEWEAVE_BODY_BINARY,[...this.graph.args,'serve','--mcp'],{stdio:['pipe','pipe','ignore']});
    const lines=createInterface({input:p.stdout})[Symbol.asyncIterator](); const timer=setTimeout(()=>p.kill(),15000);
    const send=o=>p.stdin.write(JSON.stringify({jsonrpc:'2.0',...o})+'\n');
    async function read(id){for(;;){const r=await lines.next();if(r.done)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: unexpected EOF');const m=JSON.parse(r.value);if(m.id===id)return m;}}
    try {
      send({id:1,method:'initialize',params:{protocolVersion:'2025-11-25',capabilities:{},clientInfo:{name:'lexical',version:'1'}}});
      if(!(await read(1)).result?.protocolVersion)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: initialization');
      send({method:'notifications/initialized'});send({id:2,method:'tools/list',params:{}});
      const tools=(await read(2)).result?.tools;if(tools?.length!==1 || tools[0].name!==name)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: default catalog');
      send({id:3,method:'tools/call',params:{name,arguments:args}});const reply=await read(3);
      if(reply.error||!reply.result?.content)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: call');
      const raw=reply.result.content[0]?.text;const v=JSON.parse(raw);
      fs.appendFileSync(process.env.LEX_TRACE,JSON.stringify({query:args.query,source_sha256:this.graph.input,response_sha256:hash(raw),revision:v.revision,
        roots:v.nodes.filter(n=>n.entryEvidence).map(n=>({file:n.filePath,name:n.name,line:n.startLine,kind:n.kind,available:n.code?.available===true})),sourceBytes:v.sourceBytes})+'\n');
      return reply.result;
    }finally{clearTimeout(timer);p.stdin.end();p.kill()}
  }
}
