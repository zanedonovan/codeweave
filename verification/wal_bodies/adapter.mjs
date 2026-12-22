// Adapt only original fixed fixture operations. The native process owns the SQLite handle.
// WAL size, recovery, checkpoint results, committed rows and the actual OS kill come from the subjects.
import {DatabaseConnection as Persistent} from './storage.mjs';
import {execFileSync} from 'node:child_process';
const subject=process.env.CODEWEAVE_BODY_BINARY;
const unsupported=()=>{throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION')};
export function resolveWalHealBytes(value){
  return JSON.parse(execFileSync(subject,['threshold',...(value===undefined?[]:[value])],{encoding:'utf8'}));
}
export const WAL_HEAL_THRESHOLD_BYTES=resolveWalHealBytes(process.env.SPANNERCG_WAL_HEAL_MB);
export class DatabaseConnection extends Persistent {
  static initialize(file){return new this('initialize',file)}
  // Upstream DatabaseConnection.open in the maintenance suite is a writable local connection,
  // not a read-only MCP session. The native read-only entry point is verified separately.
  static open(file){return new this('mutable',file)}
  call(op,...args){return this.child.call(JSON.stringify([op,...args]))}
  getWalAutocheckpoint(){return this.call('get_pages')}
  setWalAutocheckpoint(n){return this.call('set_pages',n)}
  getWalSizeBytes(){return this.call('size')}
  checkpointWalPassive(){return this.call('passive')}
  checkpointWalTruncate(){return this.call('truncate')}
  healOversizedWal(){return this.call('heal')}
  get db(){return this.getDb()}
  getDb(){
    return {
      pragma:(key,options)=>key==='journal_size_limit' && options?.simple===true?this.call('journal_size_limit'):unsupported(),
      exec:q=>q==='CREATE TABLE IF NOT EXISTS t (id INTEGER PRIMARY KEY, blob TEXT)'?this.call('create_fixture'):unsupported(),
      prepare:q=>{
        if(q==='INSERT INTO t (blob) VALUES (?)')return {run:value=>this.call('insert_fixture',value)};
        if(q==='SELECT COUNT(*) AS n FROM junk')return {get:()=>this.call('count_committed_junk')};
        return unsupported();
      }
    };
  }
}
export const WalCheckpointValve=unsupported,resolveWalValveMb=unsupported,watchdogProgressPaths=unsupported,stampLogChunk=unsupported;
export default unsupported;
