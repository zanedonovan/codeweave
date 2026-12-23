import {execFileSync} from 'node:child_process';
import fs from 'node:fs'; import path from 'node:path'; import {createRequire} from 'node:module';
import Base from './resolution-base.mjs'; export * from './resolution-base.mjs';
const {DatabaseSync}=createRequire(import.meta.url)('node:sqlite'), projects=new Map();
export function isPhpIncludePathRef(r){return JSON.parse(execFileSync(process.env.CODEWEAVE_PHP_PROBE,[],{input:JSON.stringify(r),encoding:'utf8'}));}
export class CodeGraph extends Base{
 static initSync(project,options={}){const cg=new CodeGraph(project);if(options.index)cg.indexAll();return cg;}
 static async init(project,options={}){return this.initSync(project,options);}
 constructor(project){super(project);projects.set(path.join(project,'.spannercg','spannercg.db'),this);}
 get db(){return {db:this.view(),close:()=>{this.ro?.close();this.ro=null}};}
 view(){
   if(!this.ro){this.ro=new DatabaseSync(this.path,{readOnly:true});this.ro.exec("CREATE TEMP VIEW edges AS SELECT src AS source,dst AS target,kind,line,col AS column FROM main.edge WHERE repo='r'; CREATE TEMP VIEW nodes AS SELECT id,name,kind,qname AS qualified_name,path AS file_path FROM main.node WHERE repo='r'");}
   return this.ro;
 }
 sql(q,...args){return this.view().prepare(q).all(...args);}
 indexAll(){this.ro?.close();this.ro=null;return this.cli('index',this.project);}
 getImpactRadius(id,depth){const w=this.cli('impact',id,'--depth',String(depth),'--json');if(w.truncated||w.root?.id!==id)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: graph');return {nodes:new Map([w.root,...w.nodes].map(n=>[n.id,n]))};}
 close(){this.ro?.close();this.ro=null;fs.rmSync(this.work,{recursive:true,force:true});}
}
export class DatabaseConnection{static open(name){const c=projects.get(name);if(!c)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: database');return {getDb:()=>c.view(),close(){}}}}
export default CodeGraph;
// The extraction suite loads its ordinary grammar helpers at suite setup. No
// selected body uses those JS extractors to answer a native graph assertion.
export * from './src/extraction/grammars';
export * from './src/extraction/languages/c-cpp';
export {normalizePath} from './src/utils';
export {extractFromSource, scanDirectory, buildDefaultIgnore, discoverEmbeddedRepoRoots, buildScopeIgnore} from './src/extraction';
