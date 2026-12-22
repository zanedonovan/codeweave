// The TS fixture supplies its callback and outcome. Rust owns the subscription,
// input classification, pending generations, deadlines, batch and retry state.
import {DatabaseConnection,CodeGraph as Base} from './storage.mjs';
export class CodeGraph extends Base{
 static initSync(project){return new CodeGraph(project)}
 sync(){const start=performance.now();const a=this.cli('sync',this.project);const sc=a.sourceChanges;
    return {filesAdded:sc.added.length,filesModified:sc.modified.length,filesRemoved:sc.removed.length,durationMs:performance.now()-start}}
}
export default CodeGraph;
export class LockUnavailableError extends Error{}
const live=new Map();
export function __setFsWatchForTests(v){
 if(v!==null)throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION');
 // Upstream resets its test emitter in afterEach. Reap any native child left behind
 // by an intentionally failing original assertion, never alter its result.
 for(const w of live.values())w.close();live.clear();
}
export function __emitWatchEventForTests(root,p){const w=live.get(root);if(!w)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: fixture not active');w.cmd('event',{path:p})}
export class FileWatcher{
 constructor(root,fn,opts){Object.assign(this,{root,fn,opts})}
 cmd(op,props={}){return this.con.child.call(JSON.stringify({op,...props}))}
 start(){
    if(!this.opts.inertForTests)throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION');
    if(!this.con)this.con=new DatabaseConnection('watch',String(this.opts.debounceMs??150));
    const started=this.cmd('start',{root:this.root});live.set(this.root,this);
    if(!this.timer)this.timer=setInterval(()=>this.poll(),15);return started;
 }
 async poll(){
   if(this.inflight||!this.con||!this.cmd('poll'))return;
   this.inflight=true;
   try {
     const paths=this.cmd('batch');let result,err;
     try {result=await this.fn(paths??undefined)}catch(e){err=e}
     if(!this.con)return;
     const before=this.cmd('degraded');
     const state=this.cmd('finish',{outcome:err instanceof LockUnavailableError?'busy':err?'failed':'ok'});
     if(state==='complete')this.opts.onSyncComplete?.(result);
     else if(state==='error')this.opts.onSyncError?.(err);
     else if(state!=='quiet')throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: unknown outcome');
     if(!before&&this.cmd('degraded'))this.opts.onDegraded?.('full repair pending');
   } finally {this.inflight=false}
 }
 isActive(){return this.cmd('active')}
 isDegraded(){return this.cmd('degraded')}
 getPendingFiles(){return this.cmd('pending').files}
 waitUntilReady(){if(!this.isActive())throw Error('native subscription inactive');return Promise.resolve()}
 stop(){this.cmd('stop');clearInterval(this.timer);this.timer=null}
 close(){if(this.con){this.stop();this.con.close();this.con=null;}}
}
