import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path';
import {fileURLToPath} from 'node:url'; import {spawnSync,execFileSync} from 'node:child_process';
const wire = fileURLToPath(new URL('./wire.py', import.meta.url));
export class CodeGraph {
  constructor(root) { this.root=root; this.dir=fs.mkdtempSync(path.join(os.tmpdir(),'input-graph-')); this.db=path.join(this.dir,'index.sqlite'); }
  static initSync(root) {return new CodeGraph(root);}
  static async init(root) {const g=new CodeGraph(root); g.indexAll(); return g;}
  indexAll(){execFileSync(process.env.CODEWEAVE_BODY_BINARY,['--db',this.db,'--repo','fixture','index',this.root],{timeout:30000});}
  close(){fs.rmSync(this.dir,{recursive:true,force:true});}
}
export default CodeGraph;
function call(graph,flags,method,params){
  const db=graph?.db ?? path.join(os.tmpdir(),'intentionally-unopened.sqlite');
  const r=spawnSync('python3',[wire],{input:JSON.stringify({db,flags,method,params}),encoding:'utf8',timeout:15000});
  if(r.status!==0) throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: stdio client failed '+String(r.stderr).slice(-180));
  const frame=JSON.parse(r.stdout);
  if(frame.error) throw Error('Native JSON-RPC '+frame.error.code+': '+frame.error.message);
  return frame.result;
}
export class ToolHandler {
  constructor(graph){this.graph=graph;}
  getTools(){return call(this.graph,this.graph?['--upstream-surface']:[],'tools/list',{}).tools;}
  execute(name,args){return call(this.graph,[],'tools/call',{name,arguments:args});}
}
export function getStaticTools(){return call(null,[],'tools/list',{}).tools;}
// Native has no public JS master array: its complete public SDK catalog is the explicit projection.
export const tools=call(null,['--tools','all'],'tools/list',{}).tools;
