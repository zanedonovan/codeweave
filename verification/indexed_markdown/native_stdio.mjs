// Adapt original tests to real persisted facts + native stdio. No text/result synthesis.
import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path';
import {spawn,execFileSync} from 'node:child_process';
import {createInterface} from 'node:readline';
import {createRequire} from 'node:module';
const {DatabaseSync}=createRequire(import.meta.url)('node:sqlite');
export const __setLoadCodeGraphForTests=()=>{}; // TS-only loader injection. Never forward a checkout path.
export class ToolHandler {
  constructor(cg){this.graph=cg}
  closeAll(){}
  async findSymbolMatches(cg,symbol){try {return JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,[...cg.args,'node',symbol,'--json'],{encoding:'utf8'})).nodes;} catch(e) {throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: symbol helper: '+e.message);}}
  async findAllSymbols(cg,symbol){return {nodes:await this.findSymbolMatches(cg,symbol)};}
  async execute(name,args){
    const p=spawn(process.env.CODEWEAVE_BODY_BINARY,[...this.graph.args,'serve','--mcp','--tools','all',...(process.env.INDEXED_RENDER==='markdown'?['--response-format','markdown']:[])],{stdio:['pipe','pipe','ignore']});
    const lines=createInterface({input:p.stdout})[Symbol.asyncIterator]();
    const closed=new Promise((resolve,reject)=>{p.once('close',resolve);p.once('error',reject);});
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
    }finally{
      p.stdin.end();
      let exit;
      const stop=setTimeout(()=>p.kill(),3000);
      try {exit=await closed;} finally {clearTimeout(stop);clearTimeout(timeout);}
      if(exit!==0)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: unclean stdio exit');
    }
  }
}
