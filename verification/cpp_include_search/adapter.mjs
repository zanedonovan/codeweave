// The first eight upstream contexts supply the input file inventory and explicit search paths.
// All resolution and source extraction are native. No callback is treated as an indexed project.
import {execFileSync} from 'node:child_process';
import path from 'node:path';
import Base from './resolution-base.mjs';
export * from './resolution-base.mjs';
const databases=new Map();
function inspect(r){return JSON.parse(execFileSync(process.env.CODEWEAVE_CPP_SDK,[],{input:JSON.stringify(r),encoding:'utf8'}));}
// Each SDK request starts a new process; there is no persistent directory cache to clear.
export function clearCppIncludeDirCache(){}
export function loadCppIncludeDirs(root){return inspect({op:'roots',root});}
export function resolveImportPath(spelling,file,language,ctx){
 if(!['cpp','c'].includes(language))throw Error('unsupported language');
 return inspect({op:'select',file,spelling,quoted:true,files:ctx.getAllFiles(),dirs:ctx.getCppIncludeDirs?.()??[]});
}
export function extractImportMappings(file,source,language){return inspect({op:'directives',language,source});}
export class CodeGraph extends Base{
 static initSync(project,options={}){const cg=new CodeGraph(project);if(options.index)cg.indexAll();return cg;}
 static async init(project,options={}){return this.initSync(project,options);}
 constructor(project){super(project);databases.set(path.join(project,'.spannercg','spannercg.db'),this);}
 getStats(){return {fileCount:this.cli('status').counts.files};}
}
export class DatabaseConnection{
 static open(db){const g=databases.get(db);if(!g)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: not the indexed database');
 return {getDb(){return {prepare(sql){const prefix="WITH edges AS (SELECT src AS source,dst AS target,kind FROM edge WHERE repo='r'), nodes AS (SELECT id,kind,path AS file_path FROM node WHERE repo='r') ";
 return {all(...args){return g.sql(prefix+sql,...args);}};}};},close(){}}; }
}
export default CodeGraph;
