import {execFileSync} from 'node:child_process';
import Project from './php-base.mjs';
export * from './php-base.mjs';
export class CodeGraph extends Project {
 static initSync(project,options={}){const cg=new CodeGraph(project);if(options.index)cg.indexAll();return cg;}
 static async init(project,options={}){return this.initSync(project,options);}
 searchNodes(q,{limit=20}={}){const r=this.cli('query',q,'--limit',String(limit),'--json');return r.nodes.map(node=>({node}));}
}
export default CodeGraph;
function probe(req){return JSON.parse(execFileSync(process.env.CODEWEAVE_IMPORT_PROBE,[],{input:JSON.stringify(req),encoding:'utf8'}));}
export function resolveImportPath(spec,from,lang,ctx){return probe({op:'path',spec,from,lang,files:ctx.getAllFiles()})}
export function extractImportMappings(from,source,lang){return probe({op:'mappings',from,source,lang})}
export function resolveJvmImport(ref,ctx){
 const key=probe({op:'jvmKey',ref});
 if(key===null)return null;
 return probe({op:'jvmMatch',ref,candidates:ctx.getNodesByQualifiedName(key)});
}
