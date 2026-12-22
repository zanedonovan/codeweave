// Adapt original signatures to operator-selected paths and real read-only stdio.
// No warning text, path classification, graph query or supposed results computed here.
import {CodeGraph as Base} from './cli-core.mjs';
import {execFileSync,spawn} from 'node:child_process';
import {createInterface} from 'node:readline';
const broken = x=>new Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+x);
function topology(start,index) {
  return JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,
    ['worktree-check','--start',start,'--index-root',index],{encoding:'utf8',timeout:8000}));
}
const messages=new WeakMap();
export function detectWorktreeIndexMismatch(start,index) {
  const check=topology(start,index);
  if(check.mismatch){if(typeof check.warning!=='string')throw broken('missing notice');messages.set(check.mismatch,check.warning)}
  return check.mismatch;
}
export function gitWorktreeRoot(p){return topology(p,p).working?.root??null}
export function gitCommonDir(p){return topology(p,p).working?.commonDir??null}
export function worktreeMismatchWarning(m){if(!messages.has(m))throw broken('unknown notice');return messages.get(m)}
export class CodeGraph extends Base {
  static initSync(p){return new CodeGraph(p)}
  clients=new Set();
  destroy(){for(const h of this.clients)h.close();super.destroy()}
}
export default CodeGraph;
export class ToolHandler {
  constructor(cg){this.setDefaultCodeGraph(cg)}
  close(){if(this.p){this.p.stdin.end();this.p.kill();this.p=null;}}
  setDefaultCodeGraph(cg){this.close();this.graph?.clients.delete(this);this.graph=cg;cg.clients.add(this)}
  setDefaultProjectHint(start){this.close();this.start=start}
  async execute(name,args){
    if(!this.p){
      const cg=this.graph;
      this.p=spawn(process.env.CODEWEAVE_BODY_BINARY,['--db',cg.archive,'--repo','suite',
        'serve','--mcp','--tools','all','--project-root',cg.project,'--worktree-start',this.start],
        {stdio:['pipe','pipe','ignore'],env:{...process.env,PATH:''}}); // even first read cannot spawn git
      this.lines=createInterface({input:this.p.stdout})[Symbol.asyncIterator]();
      this.id=0;
    }
    const p=this.p; const timeout=setTimeout(()=>p.kill(),9000);
    const send=(o)=>p.stdin.write(JSON.stringify({jsonrpc:'2.0',...o})+'\n');
    const rpc=async(method,params)=>{const id=++this.id;send({id,method,params});
      for(;;){const r=await this.lines.next();if(r.done)throw broken('early MCP EOF');
        const m=JSON.parse(r.value);if(m.id!==id)continue;if(m.error||m.result===undefined)throw broken(JSON.stringify(m.error));return m.result;}}
    try {
      if(!this.id){
        const init=await rpc('initialize',{protocolVersion:'2025-11-25',capabilities:{},clientInfo:{name:'worktree-verifier',version:'1'}});
        if(!init.protocolVersion)throw broken('failed initialize');
        send({method:'notifications/initialized'});const list=await rpc('tools/list',{});
        if(!list.tools?.some(t=>t.name===name))throw broken('tool not available');
      }
      const result=await rpc('tools/call',{name,arguments:args});
      if(!Array.isArray(result.content)||result.isError)throw broken('native read refused: '+JSON.stringify(result.content));
      return result;
    }finally{clearTimeout(timeout)}
  }
}
