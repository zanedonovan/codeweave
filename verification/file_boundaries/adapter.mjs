// Runs in two isolated temporary directories owned by this test, never a service.
import path from 'node:path';
import {spawnSync} from 'node:child_process';
import {createRequire} from 'node:module';
import {afterEach} from 'vitest';
import {CodeGraph} from './local-corpus.mjs';
import {DatabaseConnection as Persistent} from './storage.mjs';
const {DatabaseSync}=createRequire(import.meta.url)('node:sqlite');
export {CodeGraph};
export default CodeGraph;
const probe=path.join(path.dirname(process.env.CODEWEAVE_BODY_BINARY),'storage-probe');
const broken=m=>{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+m)};
const unsupported=()=>{throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION')};
const sdk=(args,body)=>{
  const r=spawnSync(probe,args,{encoding:'utf8',input:body===undefined?undefined:JSON.stringify(body),timeout:10000});
  if(r.signal||r.error||r.status!==0)broken(r.stderr||r.signal);
  try{return JSON.parse(r.stdout)}catch{broken('missing result')}
};
const owners=new Map();let next=0;
afterEach(()=>{for(const child of owners.values())child.close();owners.clear()});
export class FileLock{
  constructor(name){this.name=name;this.id=++next}
  call(op){
    if(!owners.has(this.name))owners.set(this.name,new Persistent('leases',this.name));
    const {ok,error}=owners.get(this.name).child.call(JSON.stringify([op,this.id]));
    if(ok===false)throw Error(error);
    if(ok!==true)broken('missing lease outcome');
  }
  acquire(){this.call('hold')}
  release(){this.call('release')}
  withLock(f){this.acquire();try{return f()}finally{this.release()}}
  async withLockAsync(f){this.acquire();try{return await f()}finally{this.release()}}
}
// The native admission being compared is an EXISTING regular local input. No
// pre-write entitlement and no allowSymlinkEscape override is projected.
export const validatePathWithinRoot=(root,relative,_options)=>
  sdk(['existing',root,relative])?path.join(root,relative):null;
export class DatabaseConnection{
  static initialize(file){return new this(file)}
  constructor(file){
    this.file=file;
    const r=spawnSync(process.env.CODEWEAVE_BODY_BINARY,['--db',file,'setup'],{encoding:'utf8',timeout:15000});
    if(r.error||r.signal||r.status!==0)broken('setup failed');
  }
  getDb(){return this}
  close(){} // native invocations open and close their own real handles
  prepare(sql){
    const m=/INSERT\s+INTO\s+(nodes|edges|files)\s*\(([^)]+)\)/i.exec(sql);
    if(!m)unsupported();
    const [table,cols]=[{nodes:'node',edges:'edge',files:'file'}[m[1]],m[2].split(',').map(s=>s.trim())];
    const opt={node:'decorators',edge:'metadata',file:'errors'}[table];
    if(cols.includes(opt)){
      // Native schema stores these facts differently. Ask SQLite whether this exact
      // optional field is even addressable, instead of ignoring the malformed value.
      const native=new DatabaseSync(this.file,{readOnly:true});try{
        native.prepare('SELECT '+opt+' FROM '+table+' LIMIT 0').all();
      }finally{native.close()}
      unsupported(); // A future real independent optional column needs a proper write adapter.
    }
    if(table!=='node')unsupported();
    return {run:(...args)=>{
      if(args.length!==cols.length)broken('invalid native fixture');
      const r=Object.fromEntries(cols.map((n,i)=>[n,args[i]]));
      if([r.is_exported,r.is_async,r.is_static,r.is_abstract].some(x=>x!==0))unsupported();
      return sdk(['append-node',this.file],{id:r.id,name:r.name,kind:r.kind,qualifiedName:r.qualified_name,filePath:r.file_path,language:r.language,
        startLine:r.start_line,endLine:r.end_line,startColumn:r.start_column,endColumn:r.end_column});
    }};
  }
}
export class QueryBuilder{
  constructor(db){this.db=db}
  getNodeById(id){return sdk(['batch',this.db.file],[id])[id]??null}
  getOutgoingEdges(){unsupported()}
  getFileByPath(){unsupported()}
}
export const validateProjectPath=unsupported,getDatabasePath=unsupported,ToolHandler=unsupported,tools=[],scanDirectory=unsupported,isSourceFile=unsupported;
