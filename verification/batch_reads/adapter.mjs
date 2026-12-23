// Test transport; native fixtures own all storage, projection, errors, and identity.
import fs from 'node:fs';
import path from 'node:path';
import {afterEach} from 'vitest';
import {DatabaseConnection as Persistent} from './storage.mjs';
import {CodeGraph as Base} from './cli-core.mjs';
const live=new Set();
afterEach(()=>{for(const d of live)d.finish();live.clear()});
const unsupported=()=>{throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION')};
export class DatabaseConnection extends Persistent {
    static initialize(file){return new this('initialize',file)}
    constructor(...args){super(...args);live.add(this);}
    ask(...op){
        for(const chunk of JSON.stringify(op).match(/.{1,512}/gsu)??[]){
            if(!this.child.call(JSON.stringify(['chunk',chunk])).ok)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: chunk rejected');
        }
        const r=this.child.call('["run"]');
        if(!r.ok)throw Error('native: '+r.error);
        return r.value;
    }
    getBackend(){return this.info.backend}
    getJournalMode(){return this.ask('journal')}
    async runMaintenance(){this.ask('maintenance')}
    close(){this.child?.call('["drop"]');}
    finish(){super.close()}
    getDb(){return {ask:(...v)=>this.ask(...v),prepare:sql=>{
        if(sql==='UPDATE nodes SET name = ? WHERE id = ?')return {run:(name,id)=>this.ask('raw_rename',id,name)};
        if(sql==='DELETE FROM nodes WHERE id = ?')return {run:id=>this.ask('raw_delete',id)};
        return unsupported();
    }}}
}
export class QueryBuilder {
    constructor(db){this.ask=db.ask}
    insertNode(row){return this.insertNodes([row])}
    insertNodes(rows){return this.ask('nodes',rows)}
    insertEdges(rows){return this.ask('edges',rows)}
    getNodeById(id){return this.ask('node',id)}
    getNodesByIds(ids){return new Map(Object.entries(this.ask('batch',ids)))}
    getOutgoingEdges(id){return this.ask('outgoing',id)}
}
export class CodeGraph extends Base{
    static initSync(project){return new CodeGraph(project)}
    static async init(project,o={}){const g=this.initSync(project);if(o.index)g.indexAll();return g}
    constructor(project){super(project);this.archive=path.join(project,'.spannercg','index.sqlite3')}
    getBackend(){return this.cli('archive-info').backend}
    getLastIndexedAt(){const s=this.cli('status','--json');return s.lastIndexed==null?null:Date.parse(s.lastIndexed)}
}
export default CodeGraph;
export {unsupported as runMigrations,unsupported as getCurrentVersion};
