// Adapt initialization and persisted node-kind lookup, not the output being asserted.
import {createRequire} from 'node:module';
const {DatabaseSync} = createRequire(import.meta.url)('node:sqlite');
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
export {ToolHandler} from './native_stdio.mjs';
// #195 compares the actual reply to the *reference* renderer's numerical ceiling.
export {getExploreOutputBudget} from './src/mcp/tools.ts';
export default class Graph {
  static initSync(root) {return new Graph(root)}
  constructor(root) {
    this.root = root;
    this.tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'explore-graph-'));
    this.archive = path.join(this.tmp, 'local.sqlite');
    this.args = ['--db', this.archive, '--repo', 'fixture'];
  }
  async indexAll() {
    try {
      execFileSync(process.env.CODEWEAVE_BODY_BINARY, [...this.args, 'index', this.root,
        ...(process.env.CURATED_RETAIN === 'yes' ? ['--store-source'] : [])], {timeout:60000});
    } catch (e) {throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: index setup: '+e.message);}
    const reader = new DatabaseSync(this.archive, {readOnly: true});
    this.reader = reader;
    this.db = {db:{prepare:(sql)=>{
      if(sql !== "SELECT kind FROM nodes WHERE name = 'outerThunk' LIMIT 1")
        throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION: unexpected query');
      return reader.prepare("SELECT kind FROM node WHERE repo='fixture' AND name='outerThunk' ORDER BY id LIMIT 1");
    }}};
  }
  close() {this.destroy();}
  destroy() {this.reader?.close();this.reader=undefined;fs.rmSync(this.tmp,{recursive:true,force:true});}
}
