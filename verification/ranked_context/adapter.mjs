import fs from 'node:fs'; import path from 'node:path'; import {execFileSync} from 'node:child_process';
import {createRequire} from 'node:module'; import Base,{ToolHandler} from './native_stdio.mjs';
const {DatabaseSync}=createRequire(import.meta.url)('node:sqlite');
export {ToolHandler};
function primitive(input){return JSON.parse(execFileSync(process.env.CODEWEAVE_RANK_PROBE,[],{input:JSON.stringify(input),timeout:15000}));}
export const isDistinctiveIdentifier=query=>primitive({op:'distinctive',query});
export const scorePathRelevance=(path,query,projects)=>primitive({op:'path',path,query,projects:[...(projects??[])]});
export class CodeGraph extends Base{
 static initSync(root){return new CodeGraph(root);}
 rows(sql,...args){const d=new DatabaseSync(this.db,{readOnly:true});try{return d.prepare(sql).all(...args)}finally{d.close()}}
 searchNodes(q){return this.rows('SELECT data FROM node WHERE repo=? AND name=?','isolated-project',q).map(r=>({node:JSON.parse(r.data)}));}
 getIncomingEdges(id){return this.rows('SELECT kind FROM edge WHERE repo=? AND dst=?','isolated-project',id);}
 async findRelevantContext(q){
    const val=JSON.parse((await new ToolHandler(this).execute('spannercg_explore',{query:q})).content[0].text);
    const roots=val.nodes.filter(n=>n.entryEvidence).map(n=>n.id);return {roots,nodes:new Map(val.nodes.map(n=>[n.id,n])),confidence:val.confidence};
 }
 async buildContext(q){return (await new ToolHandler(this).execute('spannercg_explore',{query:q})).content[0].text;}
 indexAll(){
   super.indexAll();const out=process.env.CODEWEAVE_CAPTURE;
   for (const [part,file] of [['adaptive','src/dispatcher.ts'],['ranking','src/app/capture/intro.tsx']]){
      if(out&&fs.existsSync(path.join(this.root,file))&&!fs.existsSync(path.join(out,part)))fs.cpSync(this.root,path.join(out,part),{recursive:true});
   }
 }
}
export default CodeGraph;
export function deriveProjectNameTokens(root){
 // The native product derives tokens from an operator ID and *published, retained*
 // fixed manifest bodies. Do not silently substitute disk reads for missing data.
 const cg=new CodeGraph(root);
 try{
 cg.indexAll();
 const fetch=p=>cg.rows('SELECT source FROM file WHERE repo=? AND path=? AND length(CAST(source AS BLOB)) <=65536','isolated-project',p)[0]?.source??null;
 return new Set(primitive({op:'projectTokens',path:path.basename(root),go:fetch('go.mod'),package:fetch('package.json')}));
 }finally{cg.close()}
}
