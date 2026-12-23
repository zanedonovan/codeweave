// Adapt only graph construction and the in-process ToolHandler API to a real native server.
import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path';
import {spawnSync,execFileSync} from 'node:child_process';
const executable=process.env.CODEWEAVE_BODY_BINARY;
export class CodeGraph {
  constructor(root) { this.root=root; this.db=path.join(root,'.fixture-codeweave.sqlite'); }
  static async init(root,options={}) { const g=new CodeGraph(root); if(options.index)g.indexAll();return g; }
  indexAll(){execFileSync(executable,['--db',this.db,'--repo','fixture','index',this.root],{timeout:30000});}
  close(){} // every native process releases its connection before returning
  destroy(){this.close();} // Vitest removes its temporary project including this database
}
export default CodeGraph;
function call(graph,flags,method,params){
 const db=graph?.db??path.join(os.tmpdir(),'unused-empty-graph.sqlite');
 const argv=['--db',db,...(graph?['--repo','fixture']:[]),'serve','--mcp',...(graph?['--project-root',graph.root]:[]),...flags];
 const frames=[{id:1,method:'initialize',params:{protocolVersion:'2025-11-25',capabilities:{},clientInfo:{name:'scope-body',version:'1'}}},{method:'notifications/initialized'},{id:2,method,params}];
 const r=spawnSync('python3',[new URL('./ordered.py',import.meta.url).pathname],{input:JSON.stringify({argv,frames}),encoding:'utf8',timeout:15000});
 if(r.status!==0)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+String(r.stderr).slice(-180));
 const [init,reply]=JSON.parse(r.stdout);
 if(init?.result?.protocolVersion!=='2025-11-25'||reply?.id!==2)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: invalid replies');
 if(reply.error)throw Error('Native JSON-RPC '+reply.error.code+': '+reply.error.message);
 return reply.result;
}
export class ToolHandler {
 constructor(graph){this.graph=graph;}
 getTools(){return call(this.graph,[],'tools/list',{}).tools;}
 execute(name,args){return call(this.graph,[],'tools/call',{name,arguments:args});}
}
export const tools=call(null,['--tools','all'],'tools/list',{}).tools;
