// Transport from fixture context to native APIs. Never guess a symbol from its basename.
import fs from 'node:fs';import os from 'node:os';import path from 'node:path';import {execFileSync} from 'node:child_process';
import {createRequire} from 'node:module'; const { DatabaseSync } = createRequire(import.meta.url)('node:sqlite');import {CodeGraph as Base} from './portable.mjs';
function sdk(framework,path,source='',paths=[]){return JSON.parse(execFileSync(process.env.DRUPAL_SDK,{input:JSON.stringify({framework,path,source,paths}),encoding:'utf8'}));}
export class CodeGraph extends Base{
 static initSync(project){return new CodeGraph(project);}
 read(sql,args){const db=new DatabaseSync(this.archive,{readOnly:true});try{return db.prepare(sql).all(...args)}finally{db.close()}}
 getNodesByKind(kind){return this.read("select id, name, kind, path as filePath from node where repo='suite' and kind=?",[kind])}
 getOutgoingEdges(id){return this.read("select dst as targetNodeId, kind from edge where repo='suite' and src=?",[id])}
}
export const drupalResolver={
 detect:ctx=>sdk('detectDrupal','composer.json',ctx.readFile('composer.json')??'',ctx.getAllFiles()),
 claimsReference:key=>sdk('claimsDrupal','ref.php',key),
 extract:(file,s)=>sdk('drupal',file,s),
 resolve:(ref,ctx)=>{
  // The pinned resolve-only fixtures inject node rows but no files. The native implementation
  // requires actual source; index the files (if supplied), and look for the actual published edge.
  const root=fs.mkdtempSync(path.join(os.tmpdir(),'drupal-input-'));const graph=CodeGraph.initSync(root);
  try{for(const p of ctx.getAllFiles()){if(path.isAbsolute(p)||p.split(/[\\/]/).some(v=>v==='..'||!v))throw Error('invalid source path');const s=ctx.readFile(p);if(s==null)continue;fs.mkdirSync(path.dirname(path.join(root,p)),{recursive:true});fs.writeFileSync(path.join(root,p),s)}
   graph.indexAll();const out=graph.getOutgoingEdges(ref.fromNodeId).filter(e=>e.kind===ref.referenceKind);return out.length===1?out[0]:null;
  }finally{graph.close();fs.rmSync(root,{recursive:true,force:true})}
 }
};
// Port has linked grammars (not an async WASM loader). Exercise both actual parsers for setup.
export function initGrammars(){const g=sdk('drupal','d/d.module','<?php function d_probe(){}');if(g.references.length!==1)throw Error('PHP grammar failed to initialize');}
export function loadAllGrammars(){const g=sdk('drupal','d/d.routing.yml',"d.probe:\n  path: '/probe'\n");if(g.nodes.length!==1)throw Error('YAML grammar failed to initialize');}
