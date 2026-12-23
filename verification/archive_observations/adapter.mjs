// Fixed local test transport. No source-resolution policy, cursor, or SQL is implemented in JS.
import fs from 'node:fs'; import path from 'node:path'; import {spawnSync} from 'node:child_process';
import {afterEach} from 'vitest'; import {DatabaseConnection as Persistent} from './storage.mjs';
const binary=process.env.CODEWEAVE_BODY_BINARY,probe=path.join(path.dirname(binary),'storage-probe'), live=new Set();
const broken=m=>{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+m)};
function exec(exe,args,input){
 const p=spawnSync(exe,args,{encoding:'utf8',input,timeout:30000,maxBuffer:6<<20});if(p.error||p.signal)broken('subprocess '+p.error);
 if(p.status!==0)throw Error(p.stderr.trim());try{return JSON.parse(p.stdout)}catch{broken('missing native JSON')}
}
function open(mode,file){
 const d=new Persistent(mode,file);
 if(d.info?.error){d.close();throw Error(d.info.error)}
 live.add(d);return d;
}
function close(d){if(live.delete(d))d.close()}
afterEach(()=>{for(const d of live)close(d)});
function ask(d,...args){const r=d.child.call(JSON.stringify(args));if(r?.ok!==true){if(r?.ok===false)throw Error(r.error);broken('invalid native response')}return r.value}
export class DatabaseConnection {
 static initialize(p){return new this('initialize',p)}
 static open(p){return new this('read',p)}
 constructor(mode,p){this.d=open(mode,p)}
 close(){close(this.d)}
 isOpen(){return ask(this.d,'open')}
 getSchemaVersion(){return ask(this.d,'version')}
 transaction(f){ask(this.d,'begin');try{const v=f();ask(this.d,'commit');return v}catch(e){ask(this.d,'rollback');throw e}}
}
export class CodeGraph {
 static initSync(root,opts={}){if(opts.config)fs.writeFileSync(path.join(root,'spannercg.json'),JSON.stringify(opts.config),{flag:'wx'});
  const file=path.join(root,'.spannercg','index.sqlite3');exec(binary,['--db',file,'setup']);return new this(root,file)}
 constructor(root,file){this.root=root;this.file=file;this.d=open('initialize',file);this.stream=null;
  this.queries={getNodesByKind:k=>ask(this.d,'eager',k),iterateNodesByKind:k=>this.iterate(k),getNodeById:id=>{
    if(!this.stream)broken('no open cursor');return this.stream.child.call(JSON.stringify(['lookup',id]))}}}
 indexAll(){return exec(binary,['--db',this.file,'--repo','r','index',this.root])}
 *iterate(k){
  if(this.stream)broken('overlapping iterator on one test adapter');const s=open('stream:'+k,this.file);this.stream=s;
  try{for(;;){const x=s.child.call('next');if(x.done===true)break;if(typeof x.id!=='string')broken('bad cursor result');yield x}}
  finally{this.stream=null;close(s)}
 }
 getStats(){return ask(this.d,'stats')}
 optimize(){ask(this.d,'optimize')}
 clear(){ask(this.d,'clear')}
 close(){close(this.d)}
}
export default CodeGraph;
export function makeSourceProvider(deps){
 async function resolve(p){
  // The unaltered fixture owns the record/retained callbacks. Marshal its actual inputs
  // on each call; deliberately DO NOT fake per-request warmup/cache behavior in JS.
  const rec=await deps.getFile(p),stored=(await deps.getStoredContents([p])).get(p)??null;
  const r=exec(probe,['source-fixture'],JSON.stringify({root:deps.projectRoot,path:p,record:rec,stored})+'\n');
  const freshness=r.checkout==='matched'?'fresh':r.checkout==='drifted'?'drifted':
    r.origin==='notIndexed'?'unindexed':'as-built';
  return {freshness,fromDisk:r.origin==='verifiedCheckout',text:r.text,rangesTrustworthy:r.text!==null};
 }
 return {resolve,text:async p=>(await resolve(p)).text,freshness:async p=>(await resolve(p)).freshness,
  prefetch:async()=>{throw Error('NATIVE_API_DIFFERENCE: no request-wide prefetch interface')}};
}
