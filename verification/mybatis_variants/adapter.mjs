import {CodeGraph as Graph} from './cli-graph.mjs';
export class CodeGraph extends Graph {
  static initSync(project) { return new CodeGraph(project); }
  getNode(id) {
    const row=this.db.db.prepare("SELECT data FROM main.node WHERE repo='suite' AND id=?").get(id);
    return row?JSON.parse(row.data):null;
  }
  getOutgoingEdges(id) { return this.edgesFor('source',id); }
  getIncomingEdges(id) { return this.edgesFor('target',id); }
  edgesFor(end,id) {
    return this.db.db.prepare(`SELECT e.value AS data FROM main.file f,json_each(f.data,'$.edges') e
      WHERE f.repo='suite' AND json_extract(e.value,'$.${end}')=? ORDER BY f.path,e.key`).all(id).map(r=>JSON.parse(r.data));
  }
}
// The immutable upstream suite initializes its reference WASM kernel in beforeAll;
// native graph operations above still go only through the Rust CLI/SQLite.
import fs from 'node:fs';
import path from 'node:path';
import {createRequire} from 'node:module';
const require=createRequire(import.meta.url);
export const {initGrammars,loadAllGrammars}=require(path.resolve(fs.realpathSync('src'),'../dist/extraction/grammars.js'));
