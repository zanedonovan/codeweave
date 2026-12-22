// Adapt original tests to real persisted facts + native stdio. No text/result synthesis.
import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path';
import {spawn,execFileSync} from 'node:child_process';
import {createInterface} from 'node:readline';
import {createRequire} from 'node:module';
const {DatabaseSync}=createRequire(import.meta.url)('node:sqlite');
export default class Graph {
  static initSync(root){return new Graph(root)}
  constructor(root){this.root=root;this.dir=fs.mkdtempSync(path.join(os.tmpdir(),'native-cfg-'));this.db=path.join(this.dir,'index.sqlite');this.args=['--db',this.db,'--repo','isolated-project'];}
  indexAll(){this.index('index')}
  sync(){this.index('sync')}
  index(op){execFileSync(process.env.CODEWEAVE_BODY_BINARY,[...this.args,op,this.root,'--store-source'],{timeout:45000,stdio:['ignore','pipe','pipe']});}
  getNodesByKind(kind){const d=new DatabaseSync(this.db,{readOnly:true});try{return d.prepare('SELECT data FROM node WHERE repo=? AND kind=? ORDER BY id').all('isolated-project',kind).map(r=>JSON.parse(r.data))}finally{d.close()}}
  close(){fs.rmSync(this.dir,{recursive:true,force:true})}
  destroy(){this.close()}
}
export const __setLoadCodeGraphForTests=()=>{}; // TS-only loader injection. Never forward a checkout path.
export class ToolHandler {
  constructor(cg){this.graph=cg}
  closeAll(){}
  async execute(name,args){
    const p=spawn(process.env.CODEWEAVE_BODY_BINARY,[...this.graph.args,'serve','--mcp','--tools','all'],{stdio:['pipe','pipe','ignore']});
    const lines=createInterface({input:p.stdout})[Symbol.asyncIterator]();
    const timeout=setTimeout(()=>p.kill(),12000);
    const send=o=>p.stdin.write(JSON.stringify({jsonrpc:'2.0',...o})+'\n');
    async function read(id){for(;;){const r=await lines.next();if(r.done)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: unexpected MCP EOF');const m=JSON.parse(r.value);if(m.id===id)return m;}}
    try {
      send({id:1,method:'initialize',params:{protocolVersion:'2025-11-25',capabilities:{},clientInfo:{name:'contract-probe',version:'1'}}});
      if(!(await read(1)).result?.protocolVersion)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: initialization');
      send({method:'notifications/initialized'});send({id:2,method:'tools/list',params:{}});
      if(!(await read(2)).result?.tools.some(t=>t.name===name))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: missing tool');
      send({id:3,method:'tools/call',params:{name,arguments:args}});
      const reply=await read(3);
      if(reply.error)throw Error('Native MCP refused original invocation: '+reply.error.message);
      if(!reply.result?.content)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: missing result');
      return reply.result;
    }finally{clearTimeout(timeout);p.stdin.end();p.kill();}
  }
}
