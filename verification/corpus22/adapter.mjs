import fs from 'node:fs'; import path from 'node:path'; import os from 'node:os';
import {spawnSync} from 'node:child_process';
const exe=process.env.CODEWEAVE_BODY_BINARY,probe=process.env.CODEWEAVE_CENSUS_SDK;
const broken=s=>{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+s)};
function run(bin,args,cwd,request) {
 const x=spawnSync(bin,args,{cwd,encoding:'utf8',input:request===undefined?undefined:JSON.stringify(request),timeout:30000,maxBuffer:2<<20});
 if(x.signal||x.error)broken('subprocess failed '+(x.error?.message||x.signal));
 if(x.status!==0)throw Error('native refused: '+String(x.stderr||x.stdout).trim());
 try{return JSON.parse(x.stdout)}catch{broken('missing native JSON')}
}
const sdk=(op,rest)=>run(probe,[],undefined,{op,...rest});
const cli=(root,...args)=>run(exe,args,root);
export const clearProjectConfigCache=()=>{}; // actual new process, no JS cached state
export const isGeneratedFile=path=>sdk('generated',{path});
export const classifyFile=(path,_generated)=>sdk('role',{path}); // actual native classifier; no reference callback
export const majorDir=path=>sdk('major',{path});
export const detectLanguage=(path,_source,extensions)=>sdk('language',{path,extensions})??'unknown';
export const isSourceFile=(path,extensions)=>detectLanguage(path,undefined,extensions)!=='unknown';
export const buildScopeIgnore=root=>({ignores:p=>cli(root,'scope','.', '--path',p).ignored});
export const loadExcludePatterns=root=>cli(root,'project-config','.').exclude;
export function addExcludePatterns(root,expected) {
 const plan=cli(root,'census','.');if(JSON.stringify(expected)!==JSON.stringify(plan.recommendedExcludes))broken('unrepresentable arbitrary edit');
 return cli(root,'census','--yes','.').newExcludes.length;
}
export const scanForCensus=root=>{const r=cli(root,'census','.');return {...r,recommendedExcludes:r.recommendedExcludes.map(pattern=>({pattern}))}};
export function previewIndexed(files,rules){const v=sdk('preview',{paths:files.map(f=>f.path),rules:[...rules]});return {indexableFiles:v.projectedFiles,topDirs:v.topDirs};}
function inTree(files,cb){
 const t=fs.mkdtempSync(path.join(os.tmpdir(),'corpus-projection-'));try{
 for(const f of files){if(f.path.split('/').some(s=>!s||s==='.'||s==='..')||path.isAbsolute(f.path))broken('invalid fixture path');
 const p=path.join(t,f.path);fs.mkdirSync(path.dirname(p),{recursive:true});fs.writeFileSync(p,'',{flag:'wx'})}
 return cb(t);
 }finally{fs.rmSync(t,{recursive:true,force:true})}
}
const originalOutput=new WeakMap();
export function buildReport(input){return inTree(input.files,t=>{
 // Real filesystem scan of the original path list; don't count a path excluded by existing config.
 if(input.existingExcludes?.length)fs.writeFileSync(path.join(t,'spannercg.json'),JSON.stringify({exclude:input.existingExcludes}),{flag:'wx'});
 const r=cli(t,'census','.');const projected={...r,languages:Object.entries(r.languages).map(([language,files])=>({language,files,...r.rolesByLanguage[language]})).sort((a,b)=>b.files-a.files||a.language.localeCompare(b.language)),
 recommendedExcludes:r.recommendedExcludes.map(pattern=>({pattern}))};originalOutput.set(projected,r);return projected;
})}
export function renderCensus(r){if(!originalOutput.has(r))broken('no native report');return JSON.stringify(originalOutput.get(r),null,2)}
export function scipAdviceFor(_languages){return inTree([],t=>{const r=cli(t,'census','.');if(!Object.hasOwn(r,'scipAdvice'))throw Error('native census does not publish per-language SCIP producer advice');return r.scipAdvice})}
export const isCodeGraphDataDir=path=>sdk('runtime',{path});
export const codeGraphDirName=()=>path.basename(path.dirname(cli(process.cwd(),'status').indexPath));
export const getCodeGraphDir=root=>path.dirname(cli(root,'status').indexPath);
export const isInitialized=root=>cli(root,'status').initialized;
export class CodeGraph{
 static isInitialized(root){return isInitialized(root)}
 static initSync(root,opts={}){cli(root,'setup');if(opts.index)cli(root,'--repo','r','index','.');return new this(root)}
 static async init(root,opts={}){return this.initSync(root,opts)}
 constructor(root){this.root=root}
 searchNodes(q){return cli(this.root,'--repo','r','query',q).nodes}
 close(){}
}
