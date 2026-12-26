// Actual local topology and a bounded test client for the published rmcp stdio server.
// No warning synthesis, no live archive-rebind emulation, no expected result fallback.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {spawn} from 'node:child_process';
import {PrivateIndex,fixtureRoot,invoke,requireFact,transport} from './checkout-cli.mjs';
const MAX_LOG=2*1024*1024,MAX_LINE=512*1024,MAX_STDERR=128*1024;
const sessions=new Set(),cleanup=new Set(),notices=new WeakMap();
let currentTitle=null,logPath=null,logBytes=0,sequence=0;
function event(record){
 requireFact(logPath&&path.isAbsolute(logPath),'missing worktree session recorder');
 const text=JSON.stringify(record)+'\n';logBytes+=Buffer.byteLength(text,'utf8');
 requireFact(logBytes<=MAX_LOG,'worktree session log budget');
 fs.appendFileSync(logPath,text);
}
export function beginWorktreeLog(file){
 requireFact(logPath===null&&typeof file==='string'&&path.isAbsolute(file),'invalid worktree log');
 fs.writeFileSync(file,'',{flag:'wx',mode:0o600});logPath=file;
 event({kind:'registry',version:1});
}
export function worktreeCase(title){
 requireFact(typeof title==='string'&&title.length>0&&title.length<=4096,'invalid worktree case title');
 currentTitle=title;
}
// The original also passes one nonexistent descendant; validate its existing
// held lexical parent and never allow a path outside the private fixture root.
export function privatePath(p){
 const tmp=fs.realpathSync(os.tmpdir());
 requireFact(typeof p==='string'&&path.isAbsolute(p)&&path.resolve(p)===p,'invalid fixture path');
 const rel=path.relative(tmp,p);
 requireFact(rel&&rel!=='..'&&!rel.startsWith('../')&&!path.isAbsolute(rel),'foreign fixture path');
 let at=tmp;const parts=rel.split(path.sep);
 for(let i=0;i<parts.length;i++){
  at=path.join(at,parts[i]);
  try{const st=fs.lstatSync(at);requireFact(st.isDirectory()&&!st.isSymbolicLink(),'unsafe fixture path')}
  catch(error){if(error.code!=='ENOENT'||i!==parts.length-1)throw error}
 }
 return p;
}
function topology(start,index){
 return transport(()=>{
  privatePath(start);fixtureRoot(index);
  const result=invoke(['worktree-check','--start',start,'--index-root',index]);
  requireFact(result&&Object.hasOwn(result,'working')&&Object.hasOwn(result,'indexed')&&Object.hasOwn(result,'mismatch'),'incomplete topology output');
  for(const tree of [result.working,result.indexed])requireFact(tree===null||(typeof tree?.root==='string'&&typeof tree?.commonDir==='string'),'invalid topology root');
  const mismatch=result.mismatch;
  requireFact(mismatch===null?(result.warning===null):(typeof mismatch?.worktreeRoot==='string'&&typeof mismatch?.indexRoot==='string'&&typeof result.warning==='string'),'invalid topology notice');
  event({kind:'topology',title:currentTitle,start,index,result});
  return result;
 });
}
export function detectWorktreeIndexMismatch(start,index){
 const result=topology(start,index);
 if(result.mismatch)notices.set(result.mismatch,result.warning);
 return result.mismatch;
}
export function gitWorktreeRoot(p){return topology(p,p).working?.root??null}
export function gitCommonDir(p){return topology(p,p).working?.commonDir??null}
export function worktreeMismatchWarning(m){requireFact(notices.has(m),'unknown topology notice');return notices.get(m)}
function error(message){return Error('BROKEN_CHECKOUT_TRANSPORT: '+message)}
function deadline(p,ms,reason){
 let timer;
 return Promise.race([p,new Promise((_,reject)=>{timer=setTimeout(()=>reject(error(reason)),ms)})]).finally(()=>clearTimeout(timer));
}
class Session{
 constructor(graph,start){
  requireFact(currentTitle&&logPath,'worktree session outside original test');
  this.title=currentTitle;this.sid=++sequence;this.id=0;this.pid=null;this.pending=null;this.fault=null;this.buffer=Buffer.alloc(0);
  this.stderr=[];this.stderrBytes=0;this.total=0;this.forced=false;this.stopPromise=null;this.closedResult=null;
  fixtureRoot(graph.root);fixtureRoot(start);
  const binary=process.env.CODEWEAVE_BODY_BINARY;
  requireFact(typeof binary==='string'&&path.isAbsolute(binary),'missing private server executable');
  this.argv=['--db',graph.db,'--repo','r','serve','--mcp','--tools','all','--project-root',graph.root,'--worktree-start',start];
  const p=spawn(binary,this.argv,{stdio:['pipe','pipe','pipe'],env:{...process.env,PATH:''}});
  this.p=p;sessions.add(this);
  this.spawned=new Promise((resolve,reject)=>{
   p.once('spawn',()=>{this.pid=p.pid;
    try{event({kind:'open',sid:this.sid,title:this.title,pid:this.pid,binary,argv:this.argv,path:'',git_protocol:process.env.GIT_ALLOW_PROTOCOL});resolve()}
    catch(e){this.fail(e);reject(e)}});
   p.once('error',e=>{this.fail(e);reject(e)});
  });
  this.closed=new Promise(resolve=>p.once('close',(code,signal)=>{this.closedResult={code,signal};if(this.pending)this.fail(error('early MCP EOF'));resolve(this.closedResult)}));
  p.stdin.on('error',e=>this.fail(e));p.stdout.on('error',e=>this.fail(e));p.stderr.on('error',e=>this.fail(e));
  p.stderr.on('data',chunk=>{
   this.stderrBytes+=chunk.length;
   if(this.stderrBytes>MAX_STDERR){this.fail(error('MCP stderr budget'));this.terminate();return}
   this.stderr.push(chunk);
  });
  p.stdout.on('data',chunk=>{
   try{
    this.total+=chunk.length;requireFact(this.total<=MAX_LOG,'MCP stdout budget');
    this.buffer=Buffer.concat([this.buffer,chunk]);
    for(;;){
     const n=this.buffer.indexOf(10);
     if(n<0){requireFact(this.buffer.length<=MAX_LINE,'MCP line budget');break}
     requireFact(n>0&&n<=MAX_LINE,'invalid MCP line size');
     const line=new TextDecoder('utf-8',{fatal:true}).decode(this.buffer.subarray(0,n));
     this.buffer=this.buffer.subarray(n+1);this.receive(line);
    }
   }catch(e){this.fail(e);this.terminate()}
  });
 }
 fail(reason){
  if(!this.fault)this.fault=error(String(reason));
  if(this.pending){const p=this.pending;this.pending=null;p.reject(this.fault)}
 }
 terminate(){if(!this.closedResult&&this.p.exitCode===null&&this.p.signalCode===null){this.forced=true;this.p.kill('SIGKILL')}}
 receive(line){
  event({kind:'response',sid:this.sid,frame:line});
  const response=JSON.parse(line),pending=this.pending;
  requireFact(pending&&response.jsonrpc==='2.0'&&response.id===pending.id&&!Object.hasOwn(response,'error')&&Object.hasOwn(response,'result'),'unmatched MCP response');
  this.pending=null;pending.resolve(response.result);
 }
 send(frame){
  requireFact(!this.fault&&!this.closedResult,'closed/unavailable MCP session');
  const raw=JSON.stringify({jsonrpc:'2.0',...frame});
  requireFact(Buffer.byteLength(raw,'utf8')<=MAX_LINE,'MCP request budget');
  event({kind:'request',sid:this.sid,frame:raw});this.p.stdin.write(raw+'\n');
 }
 async rpc(method,params){
  requireFact(this.pending===null,'concurrent MCP request');
  const id=++this.id;
  const response=new Promise((resolve,reject)=>{this.pending={id,resolve,reject}});
  response.catch(()=>{});
  try{this.send({id,method,params});return await deadline(response,9000,'MCP response timeout')}
  catch(e){this.fail(e);this.terminate();throw this.fault}
 }
 async start(){
  await deadline(this.spawned,9000,'MCP spawn timeout');
  const init=await this.rpc('initialize',{protocolVersion:'2025-11-25',capabilities:{},clientInfo:{name:'worktree-verifier',version:'1'}});
  requireFact(init.protocolVersion==='2025-11-25'&&init.serverInfo?.name==='codeweave','wrong negotiated MCP server');
  this.send({method:'notifications/initialized'});
  const list=await this.rpc('tools/list',{});
  requireFact(Array.isArray(list.tools),'invalid MCP tool list');
  this.tools=new Set(list.tools.map(t=>t.name));requireFact(this.tools.size===list.tools.length,'duplicate MCP tool');
 }
 async call(name,args){
  requireFact(this.tools?.has(name),'native tool unavailable');
  const result=await this.rpc('tools/call',{name,arguments:args});
  requireFact(Array.isArray(result.content)&&!result.isError,'native tool refused');
  return result;
 }
 shutdown(){
  if(!this.stopPromise)this.stopPromise=(async()=>{
   if(!this.closedResult)this.p.stdin.end();
   let closed;
   try{closed=await deadline(this.closed,5000,'MCP graceful close timeout')}
   catch(e){this.fail(e);this.terminate();closed=await deadline(this.closed,5000,'MCP forced close timeout')}
   requireFact(this.stderrBytes<=MAX_STDERR,'MCP stderr overflow');
   event({kind:'close',sid:this.sid,pid:this.pid,code:closed.code,signal:closed.signal,forced:this.forced,
      stderr:Buffer.concat(this.stderr).toString('base64'),tail_bytes:this.buffer.length});
   sessions.delete(this);
   // Nonzero, forced or partial closes are recorded and make precisely that
   // declaration unqualified; failure to drain at all still rejects the lane.
  })();
  return this.stopPromise;
 }
}
export class CodeGraph extends PrivateIndex{
 static initSync(p){return new CodeGraph(p)}
 clients=new Set();
 destroy(){
  const done=Promise.allSettled([...this.clients].map(h=>h.close())).then(results=>{
   super.destroy();
   const bad=results.find(v=>v.status==='rejected');if(bad)throw bad.reason;
  });
  cleanup.add(done);
  // Observe rejection immediately; afterAll still enforces the real result.
  done.catch(()=>{});
 }
}
export default CodeGraph;
export class ToolHandler{
 constructor(cg){this.graph=null;this.session=null;this.setDefaultCodeGraph(cg)}
 setDefaultCodeGraph(cg){
  requireFact(cg instanceof CodeGraph,'wrong native graph');
  if(this.session&&cg!==this.graph)throw Error('UNSUPPORTED_WORKTREE_LIVE_REBIND: native stdio index binding is startup-only');
  this.graph?.clients.delete(this);this.graph=cg;cg.clients.add(this);
 }
 setDefaultProjectHint(start){if(this.session&&start!==this.start)throw Error('UNSUPPORTED_WORKTREE_LIVE_REBIND: native stdio start binding is startup-only');this.start=fixtureRoot(start)}
 async execute(name,args){
  try{
   if(!this.session){requireFact(this.start,'missing explicit native start');this.session=new Session(this.graph,this.start);await this.session.start()}
   return await this.session.call(name,args);
  }catch(e){return transport(()=>{throw e})}
 }
 async close(){if(this.session)await this.session.shutdown()}
}
export async function finishWorktreeLog(){
 const results=await Promise.allSettled([...cleanup,...[...sessions].map(s=>s.shutdown())]);
 const bad=results.find(v=>v.status==='rejected');
 requireFact(!bad&&sessions.size===0,'unqualified worktree cleanup');
 event({kind:'complete',sessions:sequence});
}
