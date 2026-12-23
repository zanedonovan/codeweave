// Fixed fixture transport. SQLite owns its pages/checkpoints; JS does not
// fabricate worker or Promise identity. Unsupported APIs remain explicit reds.
import path from 'node:path';import fs from 'node:fs';import{execFileSync}from'node:child_process';
import{afterEach}from'vitest';import{DatabaseConnection as Persistent}from './storage.mjs';
const binary=process.env.CODEWEAVE_BODY_BINARY,probe=path.join(path.dirname(binary),'storage-probe'),live=new Set();
const mismatch=()=>{throw Error('NATIVE_API_DIFFERENCE: no JS bulk/ref/async callback facility')};
const rpc=args=>JSON.parse(execFileSync(probe,args,{encoding:'utf8'}));
export function resolveWalValveMb(raw,size){return rpc(['soft',raw===undefined?'-':raw,String(Math.floor(size??0))])}
export function parseDebounceEnv(raw){const r=rpc(['debounce',...(raw===undefined?[]:[raw])]);return r??undefined}
export class DatabaseConnection extends Persistent {
 static initialize(file){return new this('initialize',file)}
 static open(file){return new this('initialize',file)}
 constructor(...args){super(...args);live.add(this)}
 close(){if(live.delete(this))super.close()}
 ask(...v){const r=this.child.call(JSON.stringify(v));if(r?.ok!==true){if(r?.ok===false)throw Error(r.error);throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: invalid fixture response')}return r.value}
 getWalAutocheckpoint(){return this.ask('get_pages')}
 setWalAutocheckpoint(v){return this.ask('set_pages',v)}
 getWalSizeBytes(){return this.ask('size')}
 get db(){return this.getDb()}
 getDb(){const db=this;return {
   exec(s){if(s!=='CREATE TABLE IF NOT EXISTS t (id INTEGER PRIMARY KEY, blob TEXT)')return mismatch();db.ask('create_fixture')},
   prepare(s){
    if(s==='INSERT INTO t (blob) VALUES (?)')return {run:value=>db.ask('insert_fixture',value)};
    if(s==="SELECT name FROM sqlite_master WHERE type='index' AND name LIKE 'idx_%'")return {all:()=>db.ask('index_names')};
    return mismatch();
   }
 }}
 beginBulkRefLoad(){mismatch()}
 beginBulkParseLoad(){mismatch()}
}
afterEach(()=>{for(const db of live)db.close()});
export class WalCheckpointValve{
 constructor(db,soft){this.db=db;this.limit=Math.floor(soft*1024*1024)}
 check(){this.db.ask('check',this.limit)}
 // The native check above is synchronous. drain does not simulate an async worker.
 drain(){}
 backpressure(){return this.db.ask('check',this.limit)}
 foldNow(){return this.db.ask('fold')}
}
export class CodeGraph{
 static initSync(root){return new this(root)}
 constructor(root){
    const dir=path.join(root,'.spannercg');fs.mkdirSync(dir,{recursive:true});
    this.db=new DatabaseConnection('project',path.join(dir,'archive'));
 }
 pub(opts){
    if(opts?.onProgress)return mismatch(); // No JS resolver-progress hooks on the native SDK.
    return this.db.ask('index',process.env.SPANNERCG_NO_WAL_DEFER!=='1');
 }
 indexAll(opts){const {report:r}=this.pub(opts);return {success:r.published,nodesCreated:r.nodes,edgesCreated:r.structuralEdges+r.heuristicEdges}}
 sync(opts){const {report:r,modifiedNodes}=this.pub(opts);return {filesModified:r.sourceChanges.modified.length,filesAdded:r.sourceChanges.added.length,filesRemoved:r.sourceChanges.removed.length,nodesUpdated:modifiedNodes}}
 resolveReferencesBatched(){mismatch()}
 close(){this.db.close()}
}
export default CodeGraph;
