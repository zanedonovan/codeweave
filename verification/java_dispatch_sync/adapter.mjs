// Port lane for the pinned full-sync test. Run the real CLI and unchanged
// original SELECTs over repo-confined TEMP aliases for persisted SQLite tables.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path';
import {createRequire} from 'node:module';
const require = createRequire(import.meta.url);
const {DatabaseSync}=require('node:sqlite');
// Keep the original suite's grammar setup real; the subject CLI uses its own native grammars.
export const {initGrammars,loadAllGrammars}=require(path.resolve(fs.realpathSync('src'),'../dist/extraction/grammars.js'));
export class CodeGraph {
  static async init(project, options) {
    if (options.index!==false) throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION: unexpected index option');
    return new CodeGraph(project);
  }
  constructor(root) { this.root=root; this.work=fs.mkdtempSync(path.join(os.tmpdir(),'java-dispatch-')); this.db=path.join(this.work,'native.sqlite'); }
  invoke(op) { return JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,['--db',this.db,'--repo','r','--json',op,this.root],{encoding:'utf8'})); }
  async indexAll(){return this.invoke('index');}
  async sync(){
    const d=this.invoke('sync').sourceChanges;
    return {filesAdded:d.added.length,filesModified:d.modified.length,filesRemoved:d.removed.length};
  }
  get queries(){
    if(!this.reader){
      this.reader=new DatabaseSync(this.db,{readOnly:true});
      this.reader.exec(`CREATE TEMP VIEW nodes AS SELECT id,path AS file_path,name,kind,start_line,end_line FROM main.node WHERE repo='r';
        CREATE TEMP VIEW edges AS SELECT src AS source,dst AS target,kind,line,provenance FROM main.edge WHERE repo='r';`);
    }
    return {db:this.reader};
  }
  destroy(){this.reader?.close();fs.rmSync(this.work,{recursive:true,force:true});}
}
