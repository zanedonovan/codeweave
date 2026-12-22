// Adapt original operations to actual native processes. No resolver, debounce, retry,
// watch-policy decision or SQL execution is implemented in this file.
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import {spawn,execFileSync} from 'node:child_process';
import {CodeGraph as Base} from './cli-core.mjs';
const binary=process.env.CODEWEAVE_BODY_BINARY, probe=path.join(path.dirname(binary),"storage-probe");
const bad=s=>{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+s)};
const unsupported=()=>{throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION')};
const sleeper=new Int32Array(new SharedArrayBuffer(4));
function wait(f,msg,ms=12000){
  const end=Date.now()+ms;while(Date.now()<end){const v=f();if(v!==undefined)return v;Atomics.wait(sleeper,0,0,10)}bad(msg);
}
class Child {
  constructor(args){
    this.dir=fs.mkdtempSync(path.join(os.tmpdir(),'native-body-child-'));
    const input=path.join(this.dir,'input');
    execFileSync('mkfifo',['-m','600',input]);
    this.fd=fs.openSync(input,fs.constants.O_RDWR|fs.constants.O_NONBLOCK);
    this.proc=spawn('python3',[path.join(path.dirname(binary),"supervise.py"),this.dir,String(process.pid),...args],{stdio:'ignore'});this.proc.unref();
    this.lines=0;
  }
  file(n){try{return fs.readFileSync(path.join(this.dir,n),'utf8')}catch(e){if(e.code!=='ENOENT')throw e;return ''}}
  done(){return this.file('exit')!=='';}
  output(){return wait(()=>{const lines=this.file('output').split('\n');if(lines.length>this.lines+1)return JSON.parse(lines[this.lines++]);if(this.done())bad(this.file('stderr'))},'native response timeout');}
  call(op){fs.writeSync(this.fd,op+'\n');return this.output();}
  end(stop=false){
    try{
      if(!this.done()){
        if(stop)fs.writeFileSync(path.join(this.dir,'stop'),'1');
        else fs.writeSync(this.fd,'close\n');
      }
      return wait(()=>this.done()?Number(this.file('exit')):undefined,'child failed to stop');
    }finally{fs.closeSync(this.fd);fs.rmSync(this.dir,{recursive:true,force:true})}
  }
}
class Watch {
  constructor(project,work,archive){Object.assign(this,{project,work,archive})}
  start(ms=400){
    this.child=new Child([binary,'--db',this.archive,'--repo','suite','watch',this.project,'--debounce-ms',String(ms),'--reconcile-secs','3600']);
    const ready=wait(()=>{
      if(this.child.done()){if(this.child.file('stderr').includes('watch disabled:'))return false;bad(this.child.file('stderr'))}
      if(this.child.file('stderr').split('\n').includes('watch ready'))return true;
    },'watch readiness timeout');
    if(!ready){this.child.end(true);this.child=null}
    return ready;
  }
  active(){
    if(!this.child||this.child.done())return false;
    return JSON.parse(execFileSync(binary,['--db',this.archive,'writer-status'],{encoding:'utf8'})).writerActive;
  }
  stop(){if(this.child){const rc=this.child.end(true);this.child=null;if(rc!==0)bad('watch exited '+rc)}}
}
export class FileWatcher{
  constructor(project,_callback){
    this.work=fs.mkdtempSync(path.join(os.tmpdir(),'cg-watch-policy-'));
    this.watch=new Watch(project,this.work,path.join(this.work,'archive'));
  }
  start(){const ok=this.watch.start();if(!ok)fs.rmSync(this.work,{recursive:true,force:true});return ok}
  isActive(){return this.watch.active()}
  stop(){this.watch.stop();fs.rmSync(this.work,{recursive:true,force:true})}
}
export function watchDisabledReason(root,probeInputs){
  const {env,isWsl}=probeInputs;
  return JSON.parse(execFileSync(probe,['policy',root,env.SPANNERCG_NO_WATCH??'0',env.SPANNERCG_FORCE_WATCH??'0',isWsl?'1':'0'],{encoding:'utf8'}));
}
export class CodeGraph extends Base{
  static initSync(project,opts={}){
    if(opts.config)fs.writeFileSync(path.join(project,'spannercg.json'),JSON.stringify(opts.config),{flag:'wx'});
    return new CodeGraph(project);
  }
  static async init(project,opts={}){
    const cg=this.initSync(project,opts);if(opts.index) cg.indexAll();return cg;
  }
  watch(opts){this.watcher=new Watch(this.project,this.work,this.archive);return this.watcher.start(opts.debounceMs)}
  isWatching(){return this.watcher?.active()??false}
  unwatch(){this.watcher?.stop();this.watcher=null}
  getStats(){const {counts}=this.cli('status');return {fileCount:counts.files,nodeCount:counts.nodes}}
  getJournalMode(){return this.cli('archive-info').journalMode}
  getBackend(){return this.cli('archive-info').backend}
  searchNodes(q){return this.cli('query',q).nodes.map(node=>({node}))}
  getCallers(id){
    const r=this.cli('callers',id,'--limit','100');
    if(r.truncated || r.root?.id!==id || r.root?.repo!=='suite' || !Array.isArray(r.nodes) || !Array.isArray(r.edges))bad('incomplete caller graph');
    const nodes=new Map(r.nodes.filter(n=>n.repo==='suite').map(n=>[n.id,n]));
    return r.edges.filter(e=>e.kind==='calls' && e.to.repo==='suite' && e.to.id===id && e.from.repo==='suite').map(e=>{
      const node=nodes.get(e.from.id);if(!node)bad('missing caller endpoint');return {node,edge:e};
    });
  }
  close(){this.unwatch();super.close()}
}
export default CodeGraph;
export class DatabaseConnection {
  static initialize(file){return new DatabaseConnection('initialize',file)}
  static open(file){return new DatabaseConnection('read',file)}
  constructor(mode,file){this.child=new Child([probe,mode,file]);this.info=this.child.output()}
  getJournalMode(){return this.child.call('journal_mode')}
  getDb(){
    const child=this.child;
    return {pragma:k=>{if(!['busy_timeout','journal_mode'].includes(k))unsupported();return child.call(k)},
      prepare:s=>{
        switch(s){
          case 'BEGIN EXCLUSIVE':return {run:()=>child.call('begin')};
          case 'COMMIT':return {run:()=>child.call('commit')};
          case 'SELECT COUNT(*) AS c FROM nodes':return {get:()=>child.call('count_nodes')};
          default:unsupported();
        }
      }};
  }
  close(){if(this.child){const rc=this.child.end();this.child=null;if(rc!==0)bad('storage probe exited '+rc)}}
}
export function __setFsWatchForTests(v){if(v!==null)unsupported()} // original afterEach restores an unused JS hook
export const __emitWatchEventForTests=unsupported,LockUnavailableError=unsupported,ToolHandler=unsupported;
