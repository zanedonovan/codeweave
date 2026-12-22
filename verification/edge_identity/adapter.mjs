import {DatabaseConnection as Persistent} from './storage.mjs';
const unsupported=()=>{throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION')};
export class DatabaseConnection extends Persistent {
  static initialize(file){return new this('initialize',file)}
  getDb(){const call=(...v)=>this.child.call(JSON.stringify(v));
    return {call,prepare(sql){
      if(sql==='SELECT count(*) AS c FROM edges')return {get:()=>call('count')};
      if(sql==="SELECT name FROM sqlite_master WHERE type='index' AND name='idx_edges_identity'")return {get:()=>call('named_index')};
      return unsupported();
    }};
  }
}
export class QueryBuilder {
  constructor(db){this.db=db}
  insertNodes(rows){return this.db.call('nodes',rows)}
  insertEdges(rows){return this.db.call('edges',rows)}
}
export const runMigrations=unsupported,getCurrentVersion=unsupported;
