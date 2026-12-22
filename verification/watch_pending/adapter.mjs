// The original JS callback supplies outcomes. Admission, deadlines, in-flight
// generations, retry, and notification classification all run in native Rust.
import path from 'node:path';
import {DatabaseConnection} from './storage.mjs';
export const __setFsWatchForTests=x=>{if(x!==null)throw Error('unsupported OS seam')};
export default class CodeGraph{}
export class LockUnavailableError extends Error{}
const live=new Map();
export function __emitWatchEventForTests(root,p){
  const w=live.get(root);if(!w)throw Error('no active watcher for this exact fixture root');
  w.command({op:'event',path:p});
}
export class FileWatcher{
  constructor(root,fn,opts){Object.assign(this,{root,fn,opts});}
  command(request){return this.connection.child.call(JSON.stringify(request))}
  start(){
    if(!this.opts.inertForTests||live.has(this.root))throw Error('unsupported watcher shape');
    this.connection=new DatabaseConnection('watch',String(this.opts.debounceMs));
    live.set(this.root,this);
    this.timer=setInterval(()=>this.dispatch(),12);
    return true;
  }
  async dispatch(){
    if(this.dispatched||!this.connection)return;
    if(!this.command({op:'poll'}))return;
    this.dispatched=true;
    try{
      let error,result;
      try{result=await this.fn()}catch(e){error=e}
      if(!this.connection)return;
      const notice=this.command({op:'finish',outcome:error instanceof LockUnavailableError?'busy':error?'failed':'ok'});
      if(notice==='complete')this.opts.onSyncComplete?.(result);
      else if(notice==='error')this.opts.onSyncError?.(error);
      else if(notice!=='quiet')throw Error('invalid native notification');
    }finally{this.dispatched=false}
  }
  getPendingFiles(){return this.command({op:'pending'}).files}
  waitUntilReady(){if(!this.connection)throw Error('not ready');return Promise.resolve()}
  stop(){clearInterval(this.timer);live.delete(this.root);this.connection?.close();this.connection=null}
}
