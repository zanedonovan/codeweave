// Fixed local probe and actual CLI only. The JS adapter never compares inodes or implements refresh.
import path from 'node:path';import {execFileSync} from 'node:child_process';
import {DatabaseConnection as Persistent} from './storage.mjs';
export const getCodeGraphDir = root => path.join(root,'.spannercg');
const cli=process.env.CODEWEAVE_BODY_BINARY;
export class DatabaseConnection extends Persistent {
  static initialize(file){return new this('initialize',file);}
  isReplacedOnDisk(){return this.child.call('replaced');}
}
export class CodeGraph {
  static initSync(root){return new this(root)}
  constructor(root){this.root=root;this.file=path.join(getCodeGraphDir(root),'graph.sqlite');}
  async indexAll(){execFileSync(cli,['--db',this.file,'--repo','suite','index',this.root],{stdio:['ignore','pipe','pipe']});this.conn=new DatabaseConnection('read',this.file);}
  async searchNodes(q){return this.conn.child.call(JSON.stringify({query:q}));}
  reopenIfReplaced(){return this.conn.child.call('reopen');}
  destroy(){this.conn?.close();}
}
export default CodeGraph;
