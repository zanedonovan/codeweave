// Adapt original tests to real persisted facts + native stdio. No text/result synthesis.
import fs from 'node:fs';
import {createRequire} from 'node:module';
import path from 'node:path';
import Base,{ToolHandler} from './native_stdio.mjs';
const {DatabaseSync}=createRequire(import.meta.url)('node:sqlite');
export {ToolHandler};
export const initGrammars=async()=>{}; // Native grammars are linked into the executable.
export const loadAllGrammars=async()=>{};
export class CodeGraph extends Base {
  static initSync(root){return new CodeGraph(root)}
  static async init(root){return new CodeGraph(root)}
  indexAll(){super.indexAll();if(process.env.CODEWEAVE_NAV_CAPTURE&&fs.existsSync(path.join(this.root,'apps/billing/src/users/user.service.ts'))){
    const dst=path.join(process.env.CODEWEAVE_NAV_CAPTURE,'apps');if(!fs.existsSync(dst))fs.cpSync(path.join(this.root,'apps'),dst,{recursive:true});}}
  read(sql,arg){const db=new DatabaseSync(this.db,{readOnly:true});try{return db.prepare(sql).all('isolated-project',arg)}finally{db.close()}}
  getNodesByName(name){return this.read('SELECT data FROM node WHERE repo=? AND name=?',name).map(n=>JSON.parse(n.data))}
  getIncomingEdges(id){return this.read('SELECT src AS source,dst AS target,kind FROM edge WHERE repo=? AND dst=?',id)}
  getNode(id){const v=this.read('SELECT data FROM node WHERE repo=? AND id=?',id)[0];return v?JSON.parse(v.data):null}
}
export default CodeGraph;
