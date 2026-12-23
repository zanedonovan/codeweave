// Adapt original query shapes only. Source bytes, never injected names, feed the Rust front end.
import {execFileSync} from 'node:child_process';
import fs from 'node:fs'; import path from 'node:path'; import os from 'node:os';
import {CodeGraph as Graph} from './cli-graph.mjs'; import {createRequire} from 'node:module';
const {DatabaseSync}=createRequire(import.meta.url)('node:sqlite');
const inspect=(framework,path,source)=>JSON.parse(execFileSync(process.env.NEST21_SDK,[],{input:JSON.stringify({framework,path,source}),encoding:'utf8'}));
export class CodeGraph extends Graph {
 static initSync(project,options={}){
   if(options.config!==undefined)fs.writeFileSync(path.join(project,'spannercg.json'),JSON.stringify(options.config),{flag:'wx'});
   return new CodeGraph(project);
 }
 getFileDependents(file){const r=this.cli('node','--file',file,'--symbols-only'); if(r.dependentFilesTruncated||!Array.isArray(r.localDependentFiles))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: incomplete file dependents');return r.localDependentFiles;}
}
function project(c,query){
 const tmp=fs.mkdtempSync(path.join(os.tmpdir(),'nest-source-project-'));let db;
 try{const checkout=path.join(tmp,'project');fs.mkdirSync(checkout);const dst=path.join(tmp,'r.db');
   const files=new Set([...(c.getAllFiles?.()??[]),'package.json']);
   for(const f of files){ const s=c.readFile?.(f);if(typeof s!=='string')continue;
     if(path.isAbsolute(f)||f.includes('\\')||f.split('/').some(s=>!s||s==='..'||s==='.'))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: rejected path');
     const name=path.join(checkout,f);fs.mkdirSync(path.dirname(name),{recursive:true});fs.writeFileSync(name,s);
   }
   execFileSync(process.env.CODEWEAVE_BODY_BINARY,['--db',dst,'--repo','r','index',checkout]);db=new DatabaseSync(dst,{readOnly:true});return query(db);
 }finally{db?.close();fs.rmSync(tmp,{recursive:true,force:true});}
}
export const nestjsResolver={
 extract:(p,s)=>inspect('nestjs',p,s),
 detect:c=>[...new Set(['package.json',...(c.getAllFiles?.()??[])])].some(p=>{const s=c.readFile?.(p);return typeof s==='string'&&inspect('detectNest',p,s);}),
 resolve:(ref,c)=>project(c,db=>{
   const t=db.prepare(`select dst.id from edge e join node src on e.src=src.id and src.repo=e.repo join node dst on e.dst=dst.id and dst.repo=e.repo
     where e.repo='r' and src.path=? and e.line=? and e.col=? and e.kind=? and dst.name=?`).all(ref.filePath,ref.line,ref.column,ref.referenceKind,ref.referenceName);
   return t.length===1?{targetNodeId:t[0].id}:null;
 }),
 postExtract:c=>project(c,db=>db.prepare("select data from node where kind='route' and json_extract(data,'$.metadata.declaredMount.path') is not null").all().map(row=>{
    const n=JSON.parse(row.data);return {...n,name:n.name.split(' ')[0]+' '+n.metadata.declaredMount.path};
 }))
};
export const vaporResolver={extract:(p,s)=>inspect('vapor',p,s)};
export const svelteResolver={extract:(p,s)=>inspect('svelte',p,s)};
export const astroResolver={extract:(p,s)=>inspect('astro',p,s),resolve:(ref,c)=>{
 const src=c.readFile?.(ref.filePath);if(typeof src!=='string')return null;
 return project(c,db=>{
   const t=db.prepare(`select dst.id from edge e join node src on e.src=src.id and src.repo=e.repo join node dst on e.dst=dst.id and dst.repo=e.repo
     where e.repo='r' and src.path=? and e.line=? and e.col=? and e.kind=? and dst.name=?`).all(ref.filePath,ref.line,ref.column,ref.referenceKind,ref.referenceName);
   return t.length===1?{targetNodeId:t[0].id}:null;
 }); // An Astro-owned lexical spelling is not a resolved definition.
}};
