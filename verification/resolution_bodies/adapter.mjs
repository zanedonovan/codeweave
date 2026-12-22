/* Translate read methods to a real native graph; no fixture-specific branches or resolution here. */
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import { createRequire } from 'node:module';
const { DatabaseSync } = createRequire(import.meta.url)('node:sqlite');
const unavailable = () => { throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION'); };
export {unavailable as ReferenceResolver, unavailable as createResolver, unavailable as ResolutionContext, unavailable as matchReference, unavailable as resolveMethodOnType, unavailable as matchByQualifiedName, unavailable as preferCallSiteFile, unavailable as matchMethodCall, unavailable as resolveImportPath, unavailable as extractImportMappings, unavailable as resolveJvmImport, unavailable as loadCppIncludeDirs, unavailable as clearCppIncludeDirCache, unavailable as isPhpIncludePathRef, unavailable as detectFrameworks, unavailable as getAllFrameworkResolvers, unavailable as QueryBuilder, unavailable as DatabaseConnection};
export class CodeGraph {
 static initSync(project,options={}) {const cg=new CodeGraph(project);if(options.index)cg.indexAll();return cg;}
 static async init(project,options={}) {return this.initSync(project,options);}
 constructor(project) {this.project=project;this.work=fs.mkdtempSync(path.join(os.tmpdir(),'resolution-'));this.path=path.join(this.work,'native.sqlite');}
 cli(...args) {
  try {return JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,['--db',this.path,'--repo','r',...args],{encoding:'utf8',timeout:45000}));}
  catch(e){
   const msg=String(e.stderr??'');
   // A parser refusal is a real product failure before the body reaches its assertions.
   // Preserve only the first line (source filename, not command/tmp path).
   if(args[0]==='index'&&e.status===1&&/^Error: extract .+ \(snapshot unchanged on error\)/m.test(msg))
    throw Error('NATIVE_INDEX_REFUSED: '+msg.split('\n')[0]);
   throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+String(e));
  }
 }
 indexAll(){this.db?.close();this.db=null;return this.cli('index',this.project);}
 resolveReferences(){return this.indexAll();} // Index performs resolution, not a JS no-op/reimplementation.
 sql(query,...args){
  if(!this.db)this.db=new DatabaseSync(this.path,{readOnly:true});
  return this.db.prepare(query).all(...args);
 }
 async getNode(id){return this.sql("SELECT data FROM node WHERE repo='r' AND id=?",id).map(r=>JSON.parse(r.data))[0];}
 async getNodesByKind(kind){return this.sql("SELECT data FROM node WHERE repo='r' AND kind=?",kind).map(r=>JSON.parse(r.data));}
 async getIncomingEdges(id){return this.sql("SELECT src AS source,dst AS target,kind,line,col AS column,provenance FROM edge WHERE repo='r' AND dst=?",id);}
 async getOutgoingEdges(id){return this.sql("SELECT src AS source,dst AS target,kind,line,col AS column,provenance FROM edge WHERE repo='r' AND src=?",id);}
 async getCallers(id){
  const res=this.cli('callers',id,'--limit','100','--json');
  if(res.truncated||res.root?.id!==id||!Array.isArray(res.nodes)||!Array.isArray(res.edges))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: truncated/missing caller result');
  const nodes=new Map(res.nodes.map(n=>[n.id,n]));
  return res.edges.map(edge=>{
    const node=nodes.get(edge.from.id);
    if(!node||edge.to.id!==id)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: unmapped edge');
    return {node,edge:{...edge,source:edge.from.id,target:edge.to.id}};
  });
 }
 close(){this.db?.close();this.db=null;fs.rmSync(this.work,{recursive:true,force:true});}
 destroy(){this.close();}
}
export default CodeGraph;
