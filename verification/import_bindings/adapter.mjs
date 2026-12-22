// Transport only. Zero arguments dispatch to the extraction SDK probe; CLI
// commands go directly to the real executable. No source or expectation routing.
export * from './source-core.mjs';
import fs from 'node:fs'; import path from 'node:path';
import { CodeGraph as Graph } from './graph-query.mjs';
export class CodeGraph extends Graph {
  static initSync(project, {config} = {}) {
    if(config) fs.writeFileSync(path.join(project,'spannercg.json'), JSON.stringify(config), {flag:'wx'});
    return new CodeGraph(project);
  }
  getNodesByName(name) {
    return this.db.db.prepare('SELECT data FROM main.node WHERE repo=? AND name=? ORDER BY path,start_line,id')
      .all('suite',name).map(row=>JSON.parse(row.data));
  }
}
