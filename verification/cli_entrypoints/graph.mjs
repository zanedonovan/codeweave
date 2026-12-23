// Fixture setup only. Direct process calls in the test go to the installed CLI.
import fs from 'node:fs';
import path from 'node:path';
import {execFileSync} from 'node:child_process';
const binary=process.env.CODEWEAVE_BODY_BINARY;
export class CodeGraph {
  static initSync(root) {
    // All callers explicitly created this disposable checkout. A native index needs an ID.
    fs.writeFileSync(path.join(root,'spannercg.json'),JSON.stringify({repoId:'fixture'}),{flag:'wx'});
    execFileSync(binary,['setup'],{cwd:root,timeout:30000});
    return new CodeGraph(root);
  }
  static async init(root){return CodeGraph.initSync(root)}
  constructor(root){this.root=root}
  indexAll(){execFileSync(binary,['index'],{cwd:this.root,timeout:30000})}
  close(){} // Each CLI invocation released its own connection.
}
